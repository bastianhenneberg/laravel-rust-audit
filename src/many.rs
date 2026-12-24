//! Changes to many records at once, by a query: an entry for each record, all written as one batch.
//!
//! A write by query fires no model event, so the log doesn't see it by itself. These functions run it for the log:
//! inside one transaction they lock the rows the query matches, in the order of their keys, read them, change exactly
//! those rows, and write the entries, a few hundred records to a statement. Each entry keeps the query's condition as
//! SQL with placeholders, never the values bound to it. A change that changes no record writes no entry.

use std::collections::HashMap;
use std::pin::Pin;

use laravel::db::{self, Builder, col};
use laravel::model::Model;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::Action;
use crate::auditable::{Auditable, Recorded};
use crate::entry::{self, Batch, BatchEntry, FieldChange, Subject};

/// How many records one round reads, changes and writes entries for. An entry binds 16 values, so a round stays far
/// below the fewest values a statement may bind, 32 766 on SQLite.
const RECORDS_PER_ROUND: usize = 500;

/// How often a change of many records runs when the database ends it for a deadlock, the first time included, as
/// Laravel's `DB::transaction($callback, 3)`.
const ATTEMPTS: u32 = 3;

/// Deletes every record `query` matches, with an entry for each that keeps every column the log records of it, as
/// [`audit_deleted`](crate::audit_deleted) does; awaited, the number of deleted records.
///
/// When the database ends the delete for a deadlock, as MySQL and MariaDB can for two changes on the same rows, it runs
/// again from the start, up to three times in all.
///
/// ```no_run
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/auditable.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/viewer.rs"));
/// # use laravel::prelude::*;
/// # async fn example() -> laravel::Result<()> {
/// let deleted = laravel_rust_audit::delete_many(User::query().filter(User::is_active.eq(false)))
///     .with("reason", "inactive for two years")
///     .await?;
/// # let _ = deleted; Ok(()) }
/// # fn main() {}
/// ```
pub fn delete_many<M: Auditable>(query: Builder<M>) -> DeleteMany<M> {
    DeleteMany {
        query,
        context: Map::new(),
    }
}

/// Changes every record `query` matches with `update`, with an entry for each whose recorded columns changed, as
/// [`audit_updated`](crate::audit_updated) compares them; awaited, the number of changed records as `update` counts
/// them.
///
/// `update` is given a query for some of the records at a time and runs the change on it, such as with `update!`.
/// When the database ends the change for a deadlock, it runs again from the start, `update` with it, up to three times
/// in all.
/// A masked column can't be compared; name it with [`masked`](UpdateMany::masked) when `update` sets it.
///
/// ```no_run
/// # #[laravel::model::model] struct Post { id: i64, published_at: Option<laravel::time::Timestamp>, archived: bool }
/// # impl laravel_rust_audit::Auditable for Post {
/// #     fn audit_label(&self) -> String { String::new() }
/// #     fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() }
/// # }
/// # use laravel::prelude::*;
/// # use laravel::model::update;
/// # async fn example() -> laravel::Result<()> {
/// let archived = laravel_rust_audit::update_many(
///     Post::query().filter(Post::published_at.is_null()),
///     |drafts| update!(drafts { archived: true }),
/// )
/// .with("reason", "drafts older than a year")
/// .await?;
/// # let _ = archived; Ok(()) }
/// # fn main() {}
/// ```
pub fn update_many<M, F, W>(query: Builder<M>, update: F) -> UpdateMany<M, F>
where
    M: Auditable,
    F: Fn(Builder<M>) -> W + Send + Sync + 'static,
    W: IntoFuture<Output = laravel::Result<u64>>,
    W::IntoFuture: Send,
{
    UpdateMany {
        query,
        update,
        masked: Vec::new(),
        context: Map::new(),
    }
}

/// Starts the entries that `models` were deleted, one for each, as one batch.
///
/// For a delete the log runs no part of, such as SQL that returns the deleted rows. Each entry keeps every column the
/// log records of its model; one statement writes a few hundred of them. Writes nothing for no models.
///
/// ```no_run
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/auditable.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/viewer.rs"));
/// # use laravel::db;
/// # async fn example() -> laravel::Result<()> {
/// let deleted = db::query!("DELETE FROM users WHERE is_active = false RETURNING *")
///     .select_as::<User>()
///     .await?;
/// laravel_rust_audit::audit_deleted_many(&deleted).with("reason", "cleanup").await?;
/// # Ok(()) }
/// # fn main() {}
/// ```
pub fn audit_deleted_many<M: Auditable>(models: &[M]) -> PendingBatch {
    let audited = M::audited();
    PendingBatch {
        action: Action::DELETED,
        entries: models
            .iter()
            .map(|model| (Subject::of(model), FieldChange::all(audited.deleted(model))))
            .collect(),
        context: Map::new(),
    }
}

/// A delete of many records being put together; awaiting it runs it.
#[must_use = "nothing is deleted until it is awaited"]
pub struct DeleteMany<M: Model> {
    query: Builder<M>,
    context: Map<String, Value>,
}

impl<M: Model> DeleteMany<M> {
    /// Says `value` about each entry under `name`, such as why the records go. A name that marks a secret keeps
    /// `[removed]` instead of the value.
    pub fn with(mut self, name: &str, value: impl Serialize) -> Self {
        insert(&mut self.context, name, value);
        self
    }
}

impl<M: Model> std::fmt::Debug for DeleteMany<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeleteMany")
            .field("kind", &M::META.morph)
            .field("context", &self.context.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl<M: Auditable> IntoFuture for DeleteMany<M> {
    type Output = laravel::Result<u64>;
    type IntoFuture = Pin<Box<dyn Future<Output = laravel::Result<u64>> + Send>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            let Self { query, mut context } = self;
            note_condition(&mut context, &query)?;
            connection_of::<M>()?
                .transaction_with_attempts(ATTEMPTS, async |_| {
                    let keys = locked_keys(&query).await?;
                    let audited = M::audited();
                    let mut deleted = 0;
                    let mut entries = Vec::with_capacity(keys.len());
                    for round in keys.chunks(RECORDS_PER_ROUND) {
                        let records: Vec<M> = rows_of::<M>(round).get().await?;
                        deleted += rows_of::<M>(round).delete().await?;
                        entries.extend(
                            records
                                .iter()
                                .map(|record| (Subject::of(record), FieldChange::all(audited.deleted(record)))),
                        );
                    }
                    write_entries::<M>(Action::DELETED, entries, &context).await?;
                    Ok(deleted)
                })
                .await
        })
    }
}

/// An update of many records being put together; awaiting it runs it.
#[must_use = "nothing is changed until it is awaited"]
pub struct UpdateMany<M: Model, F> {
    query: Builder<M>,
    update: F,
    masked: Vec<&'static str>,
    context: Map<String, Value>,
}

impl<M: Model, F> UpdateMany<M, F> {
    /// `column` is set by the update, and recorded for each changed record only as changed, as a masked column is.
    pub fn masked<T>(mut self, column: laravel::model::Column<M, T>) -> Self {
        self.masked.push(column.name());
        self
    }

    /// Says `value` about each entry under `name`, such as why the records change. A name that marks a secret keeps
    /// `[removed]` instead of the value.
    pub fn with(mut self, name: &str, value: impl Serialize) -> Self {
        insert(&mut self.context, name, value);
        self
    }
}

impl<M: Model, F> std::fmt::Debug for UpdateMany<M, F> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateMany")
            .field("kind", &M::META.morph)
            .field("masked", &self.masked)
            .field("context", &self.context.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl<M, F, W> IntoFuture for UpdateMany<M, F>
where
    M: Auditable,
    F: Fn(Builder<M>) -> W + Send + Sync + 'static,
    W: IntoFuture<Output = laravel::Result<u64>>,
    W::IntoFuture: Send,
{
    type Output = laravel::Result<u64>;
    type IntoFuture = Pin<Box<dyn Future<Output = laravel::Result<u64>> + Send>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            let Self {
                query,
                update,
                masked,
                mut context,
            } = self;
            note_condition(&mut context, &query)?;
            connection_of::<M>()?
                .transaction_with_attempts(ATTEMPTS, async |_| {
                    let keys = locked_keys(&query).await?;
                    let audited = M::audited();
                    let mut updated = 0;
                    let mut entries: Vec<BatchEntry> = Vec::new();
                    for round in keys.chunks(RECORDS_PER_ROUND) {
                        let mut before: HashMap<M::Key, M> = rows_of::<M>(round)
                            .get::<M>()
                            .await?
                            .into_iter()
                            .map(|record| (M::META.key.get(&record).clone(), record))
                            .collect();
                        updated += update(within(&query, round)).await?;
                        let after: Vec<M> = rows_of::<M>(round).get().await?;

                        entries.extend(after.iter().filter_map(|record| {
                            let was = before.remove(M::META.key.get(record))?;
                            let mut changed = FieldChange::all(audited.compared(&was, record));
                            changed.extend(masked.iter().map(|column| FieldChange::of(column, Recorded::Masked)));
                            (!changed.is_empty()).then(|| (Subject::of(record), changed))
                        }));
                    }
                    write_entries::<M>(Action::UPDATED, entries, &context).await?;
                    Ok(updated)
                })
                .await
        })
    }
}

/// Entries for many records being put together; awaiting it writes them.
#[must_use = "entries are written only when they are awaited"]
pub struct PendingBatch {
    action: Action,
    entries: Vec<BatchEntry>,
    context: Map<String, Value>,
}

impl PendingBatch {
    /// Says `value` about each entry under `name`. A name that marks a secret keeps `[removed]` instead of the value.
    pub fn with(mut self, name: &str, value: impl Serialize) -> Self {
        insert(&mut self.context, name, value);
        self
    }
}

/// Names the records and the context's keys, never a value.
impl std::fmt::Debug for PendingBatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingBatch")
            .field("action", &self.action)
            .field("records", &self.entries.len())
            .field("context", &self.context.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl IntoFuture for PendingBatch {
    type Output = laravel::Result<()>;
    type IntoFuture = Pin<Box<dyn Future<Output = laravel::Result<()>> + Send>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            let Self {
                action,
                entries,
                context,
            } = self;
            write_as_one_batch(action, entries, &context).await
        })
    }
}

/// The keys of the records `query` matches, locked until the transaction ends, asked for in the order of the keys.
///
/// Postgres sorts before it locks, so two changes of many records on the same rows wait for each other. MySQL and
/// MariaDB lock as they read, in the order of the index the condition uses, so two of them can deadlock; the database
/// ends one, and it runs again, up to [`ATTEMPTS`] times. SQLite has no row locks; there a transaction whose rows
/// changed meanwhile fails when it writes.
async fn locked_keys<M: Model>(query: &Builder<M>) -> laravel::Result<Vec<M::Key>> {
    query
        .clone()
        .order_by(M::META.key.asc())
        .lock_for_update()
        .pluck(M::META.key)
        .await
}

/// The rows of `M` with the keys of `round`, on `M`'s connection, and nothing else of the query that found them: a
/// record the update moved out of the query's condition is still read back.
fn rows_of<M: Model>(round: &[M::Key]) -> Builder {
    let rows = db::table(M::META.table).filter(col(M::META.key.name()).is_in(round.to_vec()));
    match M::META.connection {
        Some(connection) => rows.connection(connection),
        None => rows,
    }
}

/// `query` narrowed to the locked records of `round`, for the update: its order and offset dropped, since the keys
/// say which records; its limit holds at least as many records as it locked.
fn within<M: Model>(query: &Builder<M>, round: &[M::Key]) -> Builder<M> {
    query
        .clone()
        .unordered()
        .offset(0)
        .filter(M::META.key.is_in(round.to_vec()))
}

/// The connection `M` is stored on: a change of its records locks, changes and commits there.
pub(crate) fn connection_of<M: Model>() -> laravel::Result<db::Connection> {
    M::META.connection.map_or_else(db::default_connection, db::connection)
}

/// Writes the entries of a change of records of `M`, as its last step before it commits: in its transaction when the
/// log keeps its entries on `M`'s connection, or else in a transaction of their own on the log's connection, so that a
/// failed write still undoes the change.
async fn write_entries<M: Model>(
    action: Action,
    entries: Vec<BatchEntry>,
    context: &Map<String, Value>,
) -> laravel::Result<()> {
    let log = db::default_connection()?;
    if connection_of::<M>()?.name() == log.name() {
        write_as_one_batch(action, entries, context).await
    } else {
        // Boxed, so that the future of the change that waits on it stays small.
        Box::pin(log.transaction(async |_| write_as_one_batch(action, entries, context).await)).await
    }
}

/// Writes `entries` as one batch, as many records as there are entries, a round of them to a statement; nothing for
/// none.
async fn write_as_one_batch(
    action: Action,
    mut entries: Vec<BatchEntry>,
    context: &Map<String, Value>,
) -> laravel::Result<()> {
    let batch = Batch::of(entries.len());
    while !entries.is_empty() {
        let rest = entries.split_off(entries.len().min(RECORDS_PER_ROUND));
        entry::write_batch(action, entries, context, &batch).await?;
        entries = rest;
    }
    Ok(())
}

/// Notes `query`'s condition under `condition`, as SQL with placeholders: what it asked for, never with which values.
fn note_condition<M>(context: &mut Map<String, Value>, query: &Builder<M>) -> laravel::Result<()> {
    let sql = query.to_sql()?;
    context.insert(CONDITION.to_owned(), Value::String(sql.text().to_owned()));
    Ok(())
}

/// The name under which an entry of a change by query keeps the query.
const CONDITION: &str = "condition";

fn insert(context: &mut Map<String, Value>, name: &str, value: impl Serialize) {
    context.insert(name.to_owned(), serde_json::to_value(value).unwrap_or(Value::Null));
}
