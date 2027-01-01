//! An entry of the log: the row it is stored in, and the shape it is read in.

use laravel::container::Inject;
use laravel::db::Json;
use laravel::model::{model, row};
use laravel::time::Timestamp;
use laravel_rust_support::SecretNames;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::actor::{self, Actor, Origin};
use crate::auditable::{Auditable, Recorded};
use crate::settings::Settings;
use crate::{Action, stored};

/// The row an entry is kept in. It stays inside the package, so that its columns can change without a break, and no
/// application changes or deletes an entry past the package.
#[model(table = "audit_entries")]
pub(crate) struct AuditRecord {
    pub(crate) id: i64,
    pub(crate) occurred_at: Timestamp,
    pub(crate) action: String,
    pub(crate) subject_type: String,
    pub(crate) subject_id: String,
    pub(crate) subject_label: String,
    pub(crate) actor_type: String,
    pub(crate) actor_id: Option<i64>,
    pub(crate) actor_label: Option<String>,
    pub(crate) token_id: Option<i64>,
    pub(crate) token_name: Option<String>,
    pub(crate) agent_principal: Option<String>,
    pub(crate) agent_session: Option<String>,
    pub(crate) changes: Json<Vec<FieldChange>>,
    pub(crate) context: Option<Json<Map<String, Value>>>,
    pub(crate) request_id: Option<String>,
    pub(crate) ip: Option<String>,
    pub(crate) batch_id: Option<String>,
    pub(crate) batch_size: Option<i64>,
}

/// One entry of the log, as it is read.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "AuditEntry"))]
#[non_exhaustive]
pub struct AuditEntry {
    /// Its key.
    pub id: i64,
    /// When it happened.
    #[cfg_attr(feature = "typescript", ts(as = "String"))]
    pub occurred_at: Timestamp,
    /// What happened, by its [`Action`] name.
    pub action: String,
    /// To what.
    pub subject: Subject,
    /// Who did it.
    pub actor: Actor,
    /// The columns that changed, in the order the model names them.
    pub changes: Vec<FieldChange>,
    /// What else the code that wrote it said about it.
    #[cfg_attr(feature = "typescript", ts(type = "Record<string, unknown>"))]
    pub context: Map<String, Value>,
    /// The id of the request it was made in, as the response's `X-Request-Id` header said.
    pub request_id: Option<String>,
    /// The address the request came from, unless the application keeps none.
    pub ip: Option<String>,
    /// The change of many records it is part of, such as a [`delete_many`](crate::delete_many); none for a change of
    /// one record.
    pub batch: Option<Batch>,
}

/// A change of many records at once: every entry it wrote has the same id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "AuditBatch"))]
#[non_exhaustive]
pub struct Batch {
    /// Its id, a UUID, as the `batch` filter takes it.
    pub id: String,
    /// How many records it changed, which is how many entries it wrote: one for each. Listed or found for a reader
    /// who doesn't see some of them, how many of those they see.
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub records: u64,
}

impl Batch {
    /// A new change of `records` records.
    pub(crate) fn of(records: usize) -> Self {
        Self {
            id: laravel::str::uuid().to_string(),
            records: u64::try_from(records).unwrap_or(u64::MAX),
        }
    }
}

impl From<AuditRecord> for AuditEntry {
    fn from(record: AuditRecord) -> Self {
        let actor = match (record.actor_type.as_str(), record.actor_id, record.token_id) {
            (GUEST, _, _) => Actor::Guest,
            (SYSTEM, _, _) => Actor::System,
            (CONSOLE, _, _) => Actor::Console {
                command: record.actor_label,
            },
            (SCHEDULE, _, _) => Actor::schedule(record.actor_label.unwrap_or_default()),
            (_, Some(id), Some(token_id)) => Actor::token(
                record.actor_type,
                id,
                record.actor_label.unwrap_or_default(),
                token_id,
                record.token_name.unwrap_or_default(),
            ),
            (_, Some(id), None) if record.agent_principal.is_some() => Actor::agent(
                record.actor_type,
                id,
                record.actor_label.unwrap_or_default(),
                record.agent_principal.unwrap_or_default(),
                record.agent_session,
            ),
            // The table's checks keep an id and a name with every account, and a name with every token, so the
            // defaults are never read.
            (_, id, _) => Actor::account(
                record.actor_type,
                id.unwrap_or_default(),
                record.actor_label.unwrap_or_default(),
            ),
        };

        Self {
            id: record.id,
            occurred_at: record.occurred_at,
            action: record.action,
            subject: Subject {
                kind: record.subject_type,
                key: record.subject_id,
                label: record.subject_label,
            },
            actor,
            changes: record.changes.0,
            context: record.context.map_or_else(Map::new, |context| context.0),
            request_id: record.request_id,
            ip: record.ip,
            batch: record.batch_id.map(|id| Batch {
                id,
                records: record
                    .batch_size
                    .and_then(|size| u64::try_from(size).ok())
                    .unwrap_or_default(),
            }),
        }
    }
}

/// What an entry is about: a record by its kind and key, with the name it had then.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "AuditSubject"))]
#[non_exhaustive]
pub struct Subject {
    /// The kind, such as `user`: a model's morph name, or what the application named.
    pub kind: String,
    /// Which one of that kind, such as `5` or `crm`.
    pub key: String,
    /// Its name at the time.
    pub label: String,
}

/// The longest kind of record an entry stores.
const LONGEST_KIND: usize = 32;
/// The longest key of a record an entry stores.
const LONGEST_KEY: usize = 64;

impl Subject {
    /// `model`, by its morph name and key, with its [`audit_label`](Auditable::audit_label).
    pub fn of<M: Auditable>(model: &M) -> Self {
        Self {
            kind: M::META.morph.to_owned(),
            key: M::META.key.get(model).to_string(),
            label: model.audit_label(),
        }
    }

    /// Something that isn't a model the log watches, such as a module or a setting: `kind` in lower-case letters,
    /// digits and `_`, and `key`, which is also its name until [`labeled`](Subject::labeled).
    ///
    /// ```
    /// use laravel_rust_audit::Subject;
    ///
    /// let crm = Subject::named("module", "crm").labeled("CRM");
    /// assert_eq!((crm.kind.as_str(), crm.key.as_str(), crm.label.as_str()), ("module", "crm", "CRM"));
    /// ```
    pub fn named(kind: &str, key: impl Into<String>) -> Self {
        let key = key.into();
        Self {
            kind: kind.to_owned(),
            label: key.clone(),
            key,
        }
    }

    /// The same, shown as `label`.
    #[must_use]
    pub fn labeled(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// The subject as `kind:key`, the way the log's `subject` filter takes it.
    #[must_use]
    pub fn reference(&self) -> String {
        format!("{}:{}", self.kind, self.key)
    }

    fn fault(&self) -> Option<String> {
        if let Some(fault) = kind_fault(&self.kind) {
            return Some(format!("the audit subject kind `{}` {fault}", self.kind));
        }
        (self.key.is_empty() || self.key.chars().count() > LONGEST_KEY).then(|| {
            format!(
                "the key of the audit subject `{}` is empty or longer than 64 characters",
                self.kind
            )
        })
    }
}

impl<M: Auditable> From<&M> for Subject {
    fn from(model: &M) -> Self {
        Subject::of(model)
    }
}

/// What an entry stores as the actor's type for those who are no account.
pub(crate) const GUEST: &str = "guest";
pub(crate) const CONSOLE: &str = "console";
pub(crate) const SCHEDULE: &str = "schedule";
pub(crate) const SYSTEM: &str = "system";
pub(crate) const NO_ACCOUNT: [&str; 4] = [GUEST, CONSOLE, SCHEDULE, SYSTEM];

/// Why `kind` can't name the kind of an account that acts, if it can't: as a kind of record, and none of
/// [`NO_ACCOUNT`].
pub(crate) fn actor_kind_fault(kind: &str) -> Option<&'static str> {
    kind_fault(kind).or_else(|| {
        NO_ACCOUNT
            .contains(&kind)
            .then_some("is what an entry stores for no account")
    })
}

/// Why `kind` can't name a kind of record, if it can't.
pub(crate) fn kind_fault(kind: &str) -> Option<&'static str> {
    let well_formed = !kind.is_empty()
        && kind.len() <= LONGEST_KIND
        && kind
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_');

    (!well_formed).then_some("isn't 1 to 32 lower-case letters, digits and `_`")
}

/// A column of an entry: its value before and after, or only that it changed.
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "AuditFieldChange"))]
#[non_exhaustive]
pub struct FieldChange {
    /// The column, such as `email`.
    pub field: String,
    /// Its value before; none where there was nothing before, as for a create, or it is masked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(type = "unknown"))]
    pub old: Option<Value>,
    /// Its value after; none where nothing is left, as for a delete, or it is masked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(type = "unknown"))]
    pub new: Option<Value>,
    /// It changed, and its values stay out of the log, such as a password.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub masked: bool,
}

impl FieldChange {
    /// The change as an entry keeps it: no values when its name holds a secret in this application, and otherwise its
    /// values as [`stored::value`] keeps them.
    fn kept(self, secret_names: &SecretNames) -> Self {
        if self.masked || secret_names.is_secret(&self.field) {
            return Self::of(&self.field, Recorded::Masked);
        }
        Self {
            old: self.old.map(|value| stored::value(&value, secret_names)),
            new: self.new.map(|value| stored::value(&value, secret_names)),
            ..self
        }
    }

    /// The changes of a model as its fields recorded them.
    pub(crate) fn all(recorded: Vec<(&'static str, Recorded)>) -> Vec<Self> {
        recorded
            .into_iter()
            .map(|(field, recorded)| Self::of(field, recorded))
            .collect()
    }

    pub(crate) fn of(field: &str, recorded: Recorded) -> Self {
        match recorded {
            Recorded::Set { old, new } => Self {
                field: field.to_owned(),
                old,
                new,
                masked: false,
            },
            Recorded::Masked => Self {
                field: field.to_owned(),
                old: None,
                new: None,
                masked: true,
            },
        }
    }
}

/// Writes an entry for `action` on `subject` by `actor`; nothing while the log is switched off.
pub(crate) async fn write(
    actor: Actor,
    action: Action,
    subject: Subject,
    changes: Vec<FieldChange>,
    context: Map<String, Value>,
) -> laravel::Result<()> {
    let settings = check(action, [&subject]).await?;
    if !crate::is_active().await? {
        return Ok(());
    }
    write_as(Written::by(actor, &settings)?, action, subject, changes, &context).await
}

/// Writes an entry for `action` on `subject`, by whoever acts here, even while the log is switched off, such as for
/// switching it on.
pub(crate) async fn write_while_off_too(
    action: Action,
    subject: Subject,
    changes: Vec<FieldChange>,
) -> laravel::Result<()> {
    let settings = check(action, [&subject]).await?;
    let written = Written::by(actor::current(), &settings)?;
    write_as(written, action, subject, changes, &Map::new()).await
}

async fn write_as(
    written: Written,
    action: Action,
    subject: Subject,
    changes: Vec<FieldChange>,
    context: &Map<String, Value>,
) -> laravel::Result<()> {
    let context = written.context(context);
    insert_once(vec![written.entry(action, subject, changes, context, None)]).await
}

/// Inserts `rows` so that a lost connection can't leave an entry twice. laravel-rust 0.7 runs a statement once more
/// on a new connection when the old one drops, and if the database wrote the entry before its reply was lost, the log
/// would hold it twice. A statement inside a transaction isn't run again: in the transaction of a change the entry
/// joins it as it is, otherwise it gets one of its own. A connection lost then ends in an error, with the entry
/// written once or not at all.
async fn insert_once(rows: Vec<AuditRecordRow>) -> laravel::Result<()> {
    if laravel::db::in_transaction()? {
        Box::pin(AuditRecord::insert(rows)).await?;
        return Ok(());
    }
    Box::pin(laravel::db::transaction(async |_| {
        AuditRecord::insert(rows).await?;
        Ok(())
    }))
    .await
}

/// One record's part of a [`Batch`]: which record, and its changes.
pub(crate) type BatchEntry = (Subject, Vec<FieldChange>);

/// Writes an entry for `action` on each record of `entries` with one statement, all with the same `context` and as
/// part of `batch`; nothing while the log is switched off.
pub(crate) async fn write_batch(
    action: Action,
    entries: Vec<BatchEntry>,
    context: &Map<String, Value>,
    batch: &Batch,
) -> laravel::Result<()> {
    let settings = check(action, entries.iter().map(|(subject, _)| subject)).await?;
    if !crate::is_active().await? {
        return Ok(());
    }
    let written = Written::by(actor::current(), &settings)?;
    let context = written.context(context);

    let rows = entries
        .into_iter()
        .map(|(subject, changes)| written.entry(action, subject, changes, context.clone(), Some(batch)))
        .collect();
    insert_once(rows).await
}

/// The actor's columns, each name kept as a label.
#[derive(Clone, Default)]
struct StoredActor {
    kind: String,
    id: Option<i64>,
    label: Option<String>,
    token_id: Option<i64>,
    token_name: Option<String>,
    agent_principal: Option<String>,
    agent_session: Option<String>,
}

impl StoredActor {
    fn nobody(kind: &str, label: Option<&str>) -> Self {
        Self {
            kind: kind.to_owned(),
            label: label.map(stored::label),
            ..Self::default()
        }
    }

    fn account(kind: String, id: i64, name: &str) -> Self {
        Self {
            kind,
            id: Some(id),
            label: Some(stored::label(name)),
            ..Self::default()
        }
    }
}

impl From<Actor> for StoredActor {
    fn from(actor: Actor) -> Self {
        match actor {
            Actor::Account { kind, id, name } => Self::account(kind, id, &name),
            Actor::Token {
                kind,
                id,
                name,
                token_id,
                token_name,
            } => Self {
                token_id: Some(token_id),
                token_name: Some(stored::label(&token_name)),
                ..Self::account(kind, id, &name)
            },
            Actor::Agent {
                kind,
                id,
                name,
                principal,
                session,
            } => Self {
                agent_principal: Some(stored::agent_label(&principal)),
                agent_session: session.as_deref().map(stored::agent_label),
                ..Self::account(kind, id, &name)
            },
            Actor::Guest => Self::nobody(GUEST, None),
            Actor::Console { command } => Self::nobody(CONSOLE, command.as_deref()),
            Actor::Schedule { task } => Self::nobody(SCHEDULE, Some(&task)),
            Actor::System => Self::nobody(SYSTEM, None),
        }
    }
}

/// What every entry written now shares: when, who, and from where.
struct Written {
    secret_names: SecretNames,
    occurred_at: Timestamp,
    actor: StoredActor,
    request_id: Option<String>,
    ip: Option<String>,
}

/// The log's settings, for an entry on `subjects` as `action`. Fails for an action nobody declared, and for a subject
/// whose kind can't be stored.
async fn check<'a>(
    action: Action,
    subjects: impl IntoIterator<Item = &'a Subject>,
) -> laravel::Result<Inject<Settings>> {
    let settings = laravel::resolve::<Settings>().await?;
    if !settings.knows(action) {
        return Err(laravel::Error::msg(format!(
            "the audit action `{action}` isn't declared; add it to `AuditServiceProvider::actions`"
        )));
    }
    if let Some(fault) = subjects.into_iter().find_map(Subject::fault) {
        return Err(laravel::Error::msg(fault));
    }
    Ok(settings)
}

impl Written {
    /// An entry by `actor`, written now. Fails for an actor whose kind can't be stored.
    fn by(actor: Actor, settings: &Settings) -> laravel::Result<Self> {
        if let Actor::Account { kind, .. } | Actor::Token { kind, .. } | Actor::Agent { kind, .. } = &actor
            && let Some(fault) = actor_kind_fault(kind)
        {
            return Err(laravel::Error::msg(format!("the audit actor kind `{kind}` {fault}")));
        }
        let origin = Origin::current();
        let ip = if settings.keeps_ip { origin.ip } else { None };

        Ok(Self {
            secret_names: settings.secret_names.clone(),
            occurred_at: laravel::now().timestamp(),
            actor: actor.into(),
            request_id: origin.request_id,
            ip,
        })
    }

    /// `changes` as an entry keeps them.
    fn kept(&self, changes: Vec<FieldChange>) -> Json<Vec<FieldChange>> {
        Json(
            changes
                .into_iter()
                .map(|change| change.kept(&self.secret_names))
                .collect(),
        )
    }

    /// `context` as an entry keeps it; none when it says nothing.
    fn context(&self, context: &Map<String, Value>) -> Option<Json<Map<String, Value>>> {
        (!context.is_empty()).then(|| Json(stored::context(context, &self.secret_names)))
    }

    /// The entry for `action` on `subject`, by whoever acts now, as part of `batch` if there is one.
    fn entry(
        &self,
        action: Action,
        subject: Subject,
        changes: Vec<FieldChange>,
        context: Option<Json<Map<String, Value>>>,
        batch: Option<&Batch>,
    ) -> AuditRecordRow {
        let actor = self.actor.clone();
        row!(AuditRecord {
            occurred_at: self.occurred_at,
            action: action.name().to_owned(),
            subject_type: subject.kind,
            subject_id: subject.key,
            subject_label: stored::label(&subject.label),
            actor_type: actor.kind,
            actor_id: actor.id,
            actor_label: actor.label,
            token_id: actor.token_id,
            token_name: actor.token_name,
            agent_principal: actor.agent_principal,
            agent_session: actor.agent_session,
            changes: self.kept(changes),
            context: context,
            request_id: self.request_id.clone(),
            ip: self.ip.clone(),
            batch_id: batch.map(|batch| batch.id.clone()),
            batch_size: batch.map(|batch| i64::try_from(batch.records).unwrap_or(i64::MAX)),
        })
    }
}
