//! Writing entries: by hand with [`audit`], and for the models the log watches through their events.

use std::pin::Pin;
use std::sync::Arc;

use laravel::event::{Dispatcher, Event};
use laravel::model::{Created, Deleted, Updated};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::Action;
use crate::actor::{self, Actor};
use crate::auditable::{Auditable, Recorded};
use crate::entry::{self, FieldChange, Subject};
use crate::many::connection_of;
use crate::settings::Settings;

/// Starts an entry for `action`, which happened [`on`](NewEntry::on) a record.
///
/// For what the log doesn't see by itself: a switch or setting the application keeps outside its models, or a write
/// that skips model events. A change by query goes through [`delete_many`](crate::delete_many) or
/// [`update_many`](crate::update_many) instead. The entry names whoever acts in the request, command or job.
///
/// ```no_run
/// # async fn example() -> laravel::Result<()> {
/// use laravel_rust_audit::{Action, Subject, audit};
///
/// pub const MODULE_SWITCHED: Action = Action::new("modules.switched");
///
/// audit(MODULE_SWITCHED)
///     .on(Subject::named("module", "crm").labeled("CRM"))
///     .changed("enabled", false, true)
///     .await?;
/// # Ok(()) }
/// # fn main() {}
/// ```
#[must_use = "an entry is written only when it is awaited"]
pub fn audit(action: Action) -> NewEntry {
    NewEntry { action }
}

/// Starts an entry that `model` was deleted, with every column the log records of it as it was.
///
/// For a delete that fires no model event and that the log runs no part of. A delete by query goes through
/// [`delete_many`](crate::delete_many); many rows that SQL returns, through
/// [`audit_deleted_many`](crate::audit_deleted_many).
///
/// ```no_run
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/auditable.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/viewer.rs"));
/// # use laravel::db;
/// # async fn example(id: i64) -> laravel::Result<()> {
/// let gone = db::query!("DELETE FROM users WHERE id = {id} RETURNING *").select_as::<User>().await?;
/// for user in &gone {
///     laravel_rust_audit::audit_deleted(user).await?;
/// }
/// # Ok(()) }
/// # fn main() {}
/// ```
pub fn audit_deleted<M: Auditable>(model: &M) -> PendingEntry {
    PendingEntry::of(Action::DELETED, model, M::audited().deleted(model))
}

/// Starts an entry that `before` changed to `after`, with each column the log records whose value differs.
///
/// For an update that fires no model event and that the log runs no part of, such as SQL that returns the rows; an
/// update by query goes through [`update_many`](crate::update_many). A masked column can't be compared and is left
/// out; name it with [`masked`](PendingEntry::masked) when it changed.
///
/// Awaiting an entry without any changed column writes it all the same; ask [`has_changes`](PendingEntry::has_changes)
/// first where nothing may have changed.
pub fn audit_updated<M: Auditable>(before: &M, after: &M) -> PendingEntry {
    PendingEntry::of(Action::UPDATED, after, M::audited().compared(before, after))
}

/// Starts an entry that `model` was read.
///
/// For reading the application wants on record, such as an export or a support view of someone's account. It names
/// who read it and the record, never what it holds; say why with [`with`](PendingEntry::with).
///
/// ```no_run
/// # #[laravel::model::model] struct Customer { id: i64, name: String }
/// # impl laravel_rust_audit::Auditable for Customer {
/// #     fn audit_label(&self) -> String { self.name.clone() }
/// #     fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() }
/// # }
/// # async fn example(customer: Customer) -> laravel::Result<()> {
/// laravel_rust_audit::audit_read(&customer).with("reason", "export").await?;
/// # Ok(()) }
/// # fn main() {}
/// ```
pub fn audit_read<M: Auditable>(model: &M) -> PendingEntry {
    PendingEntry::of(Action::READ, model, Vec::new())
}

/// An entry that still needs its record: call [`on`](NewEntry::on).
#[derive(Debug)]
#[must_use = "an entry is written only when it is awaited"]
pub struct NewEntry {
    action: Action,
}

impl NewEntry {
    /// The record it happened to: a model the log watches (`&user`), or a [`Subject`].
    pub fn on(self, subject: impl Into<Subject>) -> PendingEntry {
        PendingEntry {
            action: self.action,
            subject: subject.into(),
            changes: Vec::new(),
            context: Map::new(),
            actor: None,
        }
    }
}

/// An entry being put together; awaiting it writes it.
#[must_use = "an entry is written only when it is awaited"]
pub struct PendingEntry {
    action: Action,
    subject: Subject,
    changes: Vec<FieldChange>,
    context: Map<String, Value>,
    /// Who did it, where the code said so; otherwise whoever acts when the entry is written.
    actor: Option<Actor>,
}

/// Names the fields and the context's keys, never a value: they are masked only when the entry is written, and a
/// secret's value would otherwise show in a log line or a test failure.
impl std::fmt::Debug for PendingEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingEntry")
            .field("action", &self.action)
            .field("subject", &self.subject)
            .field(
                "changed",
                &self.changes.iter().map(|change| &change.field).collect::<Vec<_>>(),
            )
            .field("context", &self.context.keys().collect::<Vec<_>>())
            .field("actor", &self.actor)
            .finish()
    }
}

impl PendingEntry {
    fn of<M: Auditable>(action: Action, model: &M, changes: Vec<(&'static str, Recorded)>) -> Self {
        Self {
            action,
            subject: Subject::of(model),
            changes: FieldChange::all(changes),
            context: Map::new(),
            actor: None,
        }
    }

    /// Whether the entry names any changed column yet.
    #[must_use]
    pub fn has_changes(&self) -> bool {
        !self.changes.is_empty()
    }

    /// `field` changed from `old` to `new`. A field whose name marks a secret, such as `password` or `api_key`, is
    /// recorded only as changed.
    pub fn changed(mut self, field: &str, old: impl Serialize, new: impl Serialize) -> Self {
        let recorded = Recorded::Set {
            old: Some(serde_json::to_value(old).unwrap_or(Value::Null)),
            new: Some(serde_json::to_value(new).unwrap_or(Value::Null)),
        };
        self.changes.push(FieldChange::of(field, recorded));
        self
    }

    /// `field` changed, and its values stay out of the log.
    pub fn masked(mut self, field: &str) -> Self {
        self.changes.push(FieldChange::of(field, Recorded::Masked));
        self
    }

    /// Says `value` about the entry under `name`, such as the area a setting belongs to. A name that marks a secret
    /// keeps `[removed]` instead of the value.
    pub fn with(mut self, name: &str, value: impl Serialize) -> Self {
        self.context
            .insert(name.to_owned(), serde_json::to_value(value).unwrap_or(Value::Null));
        self
    }

    /// Names `actor` in this entry instead of whoever acts here, such as [`Actor::System`] for what the application
    /// does by itself while someone is signed in. Every other entry names who acts as before, which
    /// [`act_as`](crate::act_as) would change for all that follow. The request and its address stay in the entry, as
    /// it was made there.
    ///
    /// ```no_run
    /// # async fn example() -> laravel::Result<()> {
    /// use laravel_rust_audit::{Action, Actor, Subject, audit};
    ///
    /// pub const COUPON_EXPIRED: Action = Action::new("coupons.expired");
    ///
    /// audit(COUPON_EXPIRED)
    ///     .on(Subject::named("coupon", "WINTER"))
    ///     .by(&Actor::System)
    ///     .await?;
    /// # Ok(()) }
    /// # fn main() {}
    /// ```
    pub fn by(mut self, actor: &Actor) -> Self {
        self.actor = Some(actor.clone());
        self
    }
}

impl IntoFuture for PendingEntry {
    type Output = laravel::Result<()>;
    type IntoFuture = Pin<Box<dyn Future<Output = laravel::Result<()>> + Send>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            let actor = self.actor.unwrap_or_else(actor::current);
            entry::write(actor, self.action, self.subject, self.changes, self.context).await
        })
    }
}

/// Listens to `M`'s model events, inside the transaction that writes the model: the entry is written or rolled back
/// with the change.
pub(crate) fn watch<M: Auditable>(events: &mut Dispatcher) {
    let audited = Arc::new(M::audited());

    let columns = Arc::clone(&audited);
    events.listen_at_dispatch(move |event: Event<Created<M>>| {
        let changes = columns.created(&event.model);
        let subject = Subject::of(&event.model);
        written::<M>(Action::CREATED, subject, changes)
    });

    let columns = Arc::clone(&audited);
    events.listen_at_dispatch(move |event: Event<Updated<M>>| {
        let changes = columns.updated(&event.model, &event.changes);
        let subject = Subject::of(&event.model);
        async move {
            // A change only to columns the log doesn't record, such as `updated_at`, is no entry.
            if changes.is_empty() {
                return Ok(());
            }
            written::<M>(Action::UPDATED, subject, changes).await
        }
    });

    events.listen_at_dispatch(move |event: Event<Deleted<M>>| {
        let changes = audited.deleted(&event.model);
        let subject = Subject::of(&event.model);
        written::<M>(Action::DELETED, subject, changes)
    });
}

/// Writes the entry of a change to a watched `M`, and says when the two aren't one transaction. The change is stored
/// by then, so its entry is written all the same.
async fn written<M: Auditable>(
    action: Action,
    subject: Subject,
    changes: Vec<(&'static str, Recorded)>,
) -> laravel::Result<()> {
    let settings = laravel::resolve::<Settings>().await?;
    let one_transaction = connection_of::<M>()?.in_transaction();
    entry::write(actor::current(), action, subject, FieldChange::all(changes), Map::new()).await?;

    if one_transaction {
        return Ok(());
    }
    let model = std::any::type_name::<M>();
    if settings.requires_transaction {
        return Err(laravel::Error::msg(format!(
            "the audited model `{model}` was {action} outside a transaction, which would keep the change without its \
             entry if writing that failed; make the change inside `db::transaction`"
        )));
    }
    if laravel::config().app.debug {
        tracing::warn!(
            model,
            %action,
            "An audited model changed outside a transaction; inside `db::transaction` the change and its entry are \
             kept or rolled back together"
        );
    }
    Ok(())
}
