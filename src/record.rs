//! Writing entries: by hand with [`audit`], and for the models the log watches through their events.

use std::pin::Pin;
use std::sync::Arc;

use laravel::event::{Dispatcher, Event};
use laravel::model::{Created, Deleted, Updated};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::auditable::{Auditable, Recorded};
use crate::entry::{self, FieldChange, Subject};
use crate::{Action, stored};

/// Starts an entry for `action`, which happened [`on`](NewEntry::on) a record.
///
/// For what the log doesn't see by itself: a switch or setting the application keeps outside its models, or a write
/// that skips model events, such as `update!` on a query. The entry names whoever acts in the request, command or job.
///
/// ```ignore
/// use laravel_rust_audit::{Action, Subject, audit};
///
/// pub const MODULE_SWITCHED: Action = Action::new("modules.switched");
///
/// audit(MODULE_SWITCHED)
///     .on(Subject::named("module", "crm").labelled("CRM"))
///     .changed("enabled", false, true)
///     .await?;
/// ```
#[must_use = "an entry is written only when it is awaited"]
pub fn audit(action: Action) -> NewEntry {
    NewEntry { action }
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
        }
    }
}

/// An entry being put together; awaiting it writes it.
#[derive(Debug)]
#[must_use = "an entry is written only when it is awaited"]
pub struct PendingEntry {
    action: Action,
    subject: Subject,
    changes: Vec<FieldChange>,
    context: Map<String, Value>,
}

impl PendingEntry {
    /// `field` changed from `old` to `new`. A field whose name marks a secret, such as `password` or `api_key`, is
    /// recorded only as changed.
    pub fn changed(mut self, field: &str, old: impl Serialize, new: impl Serialize) -> Self {
        let recorded = if stored::is_secret(field) {
            Recorded::Masked
        } else {
            Recorded::Set {
                old: Some(serde_json::to_value(old).unwrap_or(Value::Null)),
                new: Some(serde_json::to_value(new).unwrap_or(Value::Null)),
            }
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
}

impl IntoFuture for PendingEntry {
    type Output = laravel::Result<()>;
    type IntoFuture = Pin<Box<dyn Future<Output = laravel::Result<()>> + Send>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(entry::write(self.action, self.subject, self.changes, self.context))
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
        written(Action::CREATED, subject, changes)
    });

    let columns = Arc::clone(&audited);
    events.listen_at_dispatch(move |event: Event<Updated<M>>| {
        let changes = columns.updated(&event.model, &event.changes);
        let subject = Subject::of(&event.model);
        async move {
            // A change only to columns the log doesn't record, such as `updated_at`, is no entry...
            if changes.is_empty() {
                return Ok(());
            }
            written(Action::UPDATED, subject, changes).await
        }
    });

    events.listen_at_dispatch(move |event: Event<Deleted<M>>| {
        let changes = audited.deleted(&event.model);
        let subject = Subject::of(&event.model);
        written(Action::DELETED, subject, changes)
    });
}

fn written(
    action: Action,
    subject: Subject,
    changes: Vec<(&'static str, Recorded)>,
) -> impl Future<Output = laravel::Result<()>> + Send {
    let changes = changes
        .into_iter()
        .map(|(field, recorded)| FieldChange::of(field, recorded))
        .collect();
    entry::write(action, subject, changes, Map::new())
}
