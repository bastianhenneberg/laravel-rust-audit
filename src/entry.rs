//! An entry of the log: the row it is stored in, and the shape it is read in.

use laravel::db::Json;
use laravel::model::{create, model};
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
    pub(crate) changes: Json<Vec<FieldChange>>,
    pub(crate) context: Option<Json<Map<String, Value>>>,
    pub(crate) request_id: Option<String>,
    pub(crate) ip: Option<String>,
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
            // The table's checks keep an id and a name with every account, and a name with every token...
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
    /// digits and `_`, and `key`, which is also its name until [`labelled`](Subject::labelled).
    ///
    /// ```
    /// use laravel_rust_audit::Subject;
    ///
    /// let crm = Subject::named("module", "crm").labelled("CRM");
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
    pub fn labelled(mut self, label: impl Into<String>) -> Self {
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

/// Writes an entry for `action` on `subject`, by whoever acts here; nothing while the log is switched off.
pub(crate) async fn write(
    action: Action,
    subject: Subject,
    changes: Vec<FieldChange>,
    context: Map<String, Value>,
) -> laravel::Result<()> {
    let settings = laravel::resolve::<Settings>().await?;
    if !settings.knows(action) {
        return Err(laravel::abort_with(
            500,
            format!("the audit action `{action}` isn't declared; add it to `AuditServiceProvider::actions`"),
        ));
    }
    if let Some(fault) = subject.fault() {
        return Err(laravel::abort_with(500, fault));
    }

    if !crate::is_active().await? {
        return Ok(());
    }

    let actor = actor::current();
    if let Actor::Account { kind, .. } | Actor::Token { kind, .. } = &actor
        && let Some(fault) = actor_kind_fault(kind)
    {
        return Err(laravel::abort_with(
            500,
            format!("the audit actor kind `{kind}` {fault}"),
        ));
    }
    let origin = Origin::current();
    let (actor_type, actor_id, actor_label, token_id, token_name) = match actor {
        Actor::Account { kind, id, name } => (kind, Some(id), Some(stored::label(&name)), None, None),
        Actor::Token {
            kind,
            id,
            name,
            token_id,
            token_name,
        } => (
            kind,
            Some(id),
            Some(stored::label(&name)),
            Some(token_id),
            Some(stored::label(&token_name)),
        ),
        Actor::Guest => (GUEST.to_owned(), None, None, None, None),
        Actor::Console { command } => (
            CONSOLE.to_owned(),
            None,
            command.map(|command| stored::label(&command)),
            None,
            None,
        ),
        Actor::Schedule { task } => (SCHEDULE.to_owned(), None, Some(stored::label(&task)), None, None),
        Actor::System => (SYSTEM.to_owned(), None, None, None, None),
    };

    create!(AuditRecord {
        occurred_at: laravel::now().timestamp(),
        action: action.name().to_owned(),
        subject_type: subject.kind,
        subject_id: subject.key,
        subject_label: stored::label(&subject.label),
        actor_type: actor_type,
        actor_id: actor_id,
        actor_label: actor_label,
        token_id: token_id,
        token_name: token_name,
        changes: Json(
            changes
                .into_iter()
                .map(|change| change.kept(&settings.secret_names))
                .collect()
        ),
        context: (!context.is_empty()).then(|| Json(stored::context(&context, &settings.secret_names))),
        request_id: origin.request_id,
        ip: if settings.keeps_ip { origin.ip } else { None },
    })
    .quietly()
    .await?;

    Ok(())
}
