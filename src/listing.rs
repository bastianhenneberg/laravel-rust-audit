//! Reading the log: newest first, narrowed down as the URL's query or a tool's arguments ask.

use std::collections::{BTreeSet, HashMap};

use laravel::db::{self, Condition, col};
use laravel::model::Model;
use laravel::pagination::CursorPaginator;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::entry::{AuditEntry, AuditRecord, NO_ACCOUNT, Subject};
use crate::viewer::{AuditViewer, allowed};

/// How many entries a page lists.
pub const PER_PAGE: u64 = 50;

/// What the log is narrowed to, as the URL's query asks.
///
/// A value that doesn't parse is left out, as if it weren't asked for, and so is one with a control character, which
/// no action, kind or key holds and the database refuses.
#[laravel::query]
#[derive(Debug, Default)]
pub struct AuditFilter {
    /// Only what this one did: `kind:id` such as `user:5`, or `guest`, `console`, `schedule` or `system`.
    #[validate(max_length(100))]
    pub actor: Option<String>,
    /// Only what happened to this record: `kind:key` such as `user:5`.
    #[validate(max_length(100))]
    pub subject: Option<String>,
    /// Only this action, such as `updated`.
    #[validate(max_length(64))]
    pub action: Option<String>,
    /// Only the entries of one change of many records, by its [`Batch`](crate::Batch) id.
    #[validate(max_length(36))]
    pub batch: Option<String>,
    /// Only from this day on.
    pub from: Option<Date>,
    /// Only up to this day, the whole day included.
    pub to: Option<Date>,
    /// Where the page starts, as the previous page's link says.
    #[validate(max_length(512))]
    pub cursor: Option<String>,
}

/// Whom an `actor` filter names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub(crate) enum ActorFilter {
    Account { kind: String, id: i64 },
    Nobody(&'static str),
}

impl AuditFilter {
    pub(crate) fn actor(&self) -> Option<ActorFilter> {
        let actor = asked(self.actor.as_deref())?;
        if let Some(nobody) = NO_ACCOUNT.iter().find(|nobody| **nobody == actor) {
            return Some(ActorFilter::Nobody(nobody));
        }
        let (kind, id) = actor.split_once(':')?;
        Some(ActorFilter::Account {
            kind: kind.to_owned(),
            id: id.parse().ok()?,
        })
    }

    fn action(&self) -> Option<&str> {
        asked(self.action.as_deref())
    }

    fn batch(&self) -> Option<&str> {
        asked(self.batch.as_deref())
    }

    pub(crate) fn subject(&self) -> Option<(&str, &str)> {
        asked(self.subject.as_deref())?
            .split_once(':')
            .filter(|(kind, key)| !kind.is_empty() && !key.is_empty())
    }

    /// The filter as it was understood, for the page to show: what didn't parse is `null`.
    #[cfg(any(feature = "ui", feature = "mcp"))]
    pub(crate) fn understood(&self) -> Understood {
        Understood {
            actor: self.actor().map(|_| self.actor.clone().unwrap_or_default()),
            subject: self.subject().map(|_| self.subject.clone().unwrap_or_default()),
            action: self.action().map(str::to_owned),
            batch: self.batch().map(str::to_owned),
            from: self.from,
            to: self.to,
        }
    }

    fn condition(&self) -> Condition {
        let mut conditions = Vec::new();
        match self.actor() {
            Some(ActorFilter::Account { kind, id }) => {
                conditions.push(AuditRecord::actor_type.eq(kind) & AuditRecord::actor_id.eq(id));
            }
            Some(ActorFilter::Nobody(kind)) => conditions.push(AuditRecord::actor_type.eq(kind)),
            None => {}
        }
        if let Some((kind, key)) = self.subject() {
            conditions.push(AuditRecord::subject_type.eq(kind.to_owned()) & AuditRecord::subject_id.eq(key.to_owned()));
        }
        if let Some(action) = self.action() {
            conditions.push(AuditRecord::action.eq(action));
        }
        if let Some(batch) = self.batch() {
            conditions.push(AuditRecord::batch_id.eq(batch));
        }
        // A day beyond the last moment a timestamp holds: nothing happened from then on, and everything up to then, so
        // such a `from` matches no entry and such a `to` every one.
        if let Some(from) = self.from {
            conditions.push(match start_of(from) {
                Some(start) => AuditRecord::occurred_at.ge(start),
                None => db::any(Vec::<Condition>::new()),
            });
        }
        if let Some(end) = self.to.and_then(end_of) {
            conditions.push(AuditRecord::occurred_at.lt(end));
        }

        db::all(conditions)
    }
}

/// `text`, unless it holds a control character.
fn asked(text: Option<&str>) -> Option<&str> {
    text.filter(|text| !text.chars().any(char::is_control))
}

/// The filter as the page shows it.
#[cfg(any(feature = "ui", feature = "mcp"))]
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "AuditQuery"))]
pub(crate) struct Understood {
    actor: Option<String>,
    subject: Option<String>,
    action: Option<String>,
    batch: Option<String>,
    #[cfg_attr(feature = "typescript", ts(as = "Option<String>"))]
    from: Option<Date>,
    #[cfg_attr(feature = "typescript", ts(as = "Option<String>"))]
    to: Option<Date>,
}

/// What a reader doesn't see: the entries about any of `subjects` and those an account among them made, and the
/// entries about a record of one of `kinds` and those an account of one of them made.
#[derive(Debug, Default)]
pub(crate) struct Hidden {
    pub(crate) subjects: Vec<Subject>,
    pub(crate) kinds: Vec<&'static str>,
}

impl Hidden {
    fn condition(&self) -> Condition {
        AuditRecord::subject_type.is_not_in(self.kinds.clone())
            & AuditRecord::actor_type.is_not_in(self.kinds.clone())
            & not_about(&self.subjects)
    }
}

/// A page of the entries `filter` asks for, newest first, [`PER_PAGE`] to a page, for `viewer`: what the page lists,
/// for an application's own uses.
///
/// It knows the account, not a token or an agent. A route or tool of your own that answers to one that may see less
/// than its holder hides what it doesn't see itself, as the package's MCP tools do with `AuditHolder::hidden_through`
/// and `hidden_kinds_through` (feature `mcp`).
///
/// # Errors
///
/// `404` when `viewer` may not read the log, and when the database fails.
pub async fn list(viewer: &impl AuditViewer, filter: &AuditFilter) -> laravel::Result<CursorPaginator<AuditEntry>> {
    allowed(viewer).await?;
    let hidden = Hidden {
        subjects: viewer.hidden_in_audit().await?,
        ..Hidden::default()
    };

    listed(filter, &hidden).await
}

/// A page of the entries `filter` asks for, without those `hidden` names, for someone who may read the log.
pub(crate) async fn listed(filter: &AuditFilter, hidden: &Hidden) -> laravel::Result<CursorPaginator<AuditEntry>> {
    let found = AuditRecord::query()
        .filter(filter.condition() & hidden.condition())
        .order_by(AuditRecord::occurred_at.desc())
        .order_by(AuditRecord::id.desc())
        .cursor_paginate(PER_PAGE)
        .cursor(filter.cursor.clone())
        .await?;
    let shown = shown_of_batches(found.items(), hidden).await?;

    Ok(found.map(|record| counted(record.into(), &shown)))
}

/// The newest `limit` entries `filter` asks for, for the console, which acts as the operator.
pub(crate) async fn newest(filter: &AuditFilter, limit: u64) -> laravel::Result<Vec<AuditRecord>> {
    AuditRecord::query()
        .filter(filter.condition())
        .order_by(AuditRecord::occurred_at.desc())
        .order_by(AuditRecord::id.desc())
        .limit(limit)
        .get()
        .await
}

/// The entry `id`, for `viewer`.
///
/// Like [`list`], it knows the account, not a token or an agent.
///
/// # Errors
///
/// `404` when `viewer` may not read the log, or there is no such entry; and when the database fails.
pub async fn find(viewer: &impl AuditViewer, id: i64) -> laravel::Result<AuditEntry> {
    allowed(viewer).await?;
    let hidden = Hidden {
        subjects: viewer.hidden_in_audit().await?,
        ..Hidden::default()
    };

    found(id, &hidden).await
}

/// The entry `id`, unless `hidden` names it, for someone who may read the log.
pub(crate) async fn found(id: i64, hidden: &Hidden) -> laravel::Result<AuditEntry> {
    let record = AuditRecord::query()
        .filter(AuditRecord::id.eq(id) & hidden.condition())
        .first()
        .await?
        .or_abort(404)?;
    let shown = shown_of_batches(std::slice::from_ref(&record), hidden).await?;

    Ok(counted(record.into(), &shown))
}

/// How many entries of each change of many records among `records` the reader sees, when `hidden` leaves some of them
/// out: a hidden kind takes all entries of a change or none, as they are about one kind and made by one account, but
/// a hidden record can take some. Nothing to count when no record is hidden or no entry is part of a change.
async fn shown_of_batches(records: &[AuditRecord], hidden: &Hidden) -> laravel::Result<HashMap<String, i64>> {
    let batches: BTreeSet<&str> = records.iter().filter_map(|record| record.batch_id.as_deref()).collect();
    if hidden.subjects.is_empty() || batches.is_empty() {
        return Ok(HashMap::new());
    }
    let counts = db::table(AuditRecord::META.table)
        .select(("batch_id", col("*").count().alias("shown")))
        .filter(AuditRecord::batch_id.is_in(Vec::from_iter(batches)) & hidden.condition())
        .group_by(["batch_id"])
        .get::<(String, i64)>()
        .await?;

    Ok(counts.into_iter().collect())
}

/// `entry`, its change of many records counted as `shown` says, if it says.
fn counted(mut entry: AuditEntry, shown: &HashMap<String, i64>) -> AuditEntry {
    if let Some(batch) = entry.batch.as_mut()
        && let Some(count) = shown.get(&batch.id)
    {
        batch.records = u64::try_from(*count).unwrap_or_default();
    }
    entry
}

/// Leaves out the entries about any of `hidden`, and those an account among them made.
fn not_about(hidden: &[Subject]) -> Condition {
    db::all(hidden.iter().map(|subject| {
        let about =
            AuditRecord::subject_type.eq(subject.kind.clone()) & AuditRecord::subject_id.eq(subject.key.clone());
        let made_by = match subject.key.parse::<i64>() {
            // The table's check keeps an id with every account, so `is_not_null` changes no answer; it keeps a
            // missing id from turning `NOT (...)` into NULL, which would hide the entry.
            Ok(id) => {
                AuditRecord::actor_type.eq(subject.kind.clone())
                    & AuditRecord::actor_id.is_not_null()
                    & AuditRecord::actor_id.eq(id)
            }
            Err(_) => db::any(Vec::<Condition>::new()),
        };
        !(about | made_by)
    }))
}

/// The first moment of `day`, in UTC like every time the log keeps; none for a day beyond the last moment a timestamp
/// holds.
fn start_of(day: Date) -> Option<Timestamp> {
    Some(day.at(0, 0, 0, 0).in_tz("UTC").ok()?.timestamp())
}

/// The first moment after `day`; none when there is no later one.
fn end_of(day: Date) -> Option<Timestamp> {
    start_of(day.tomorrow().ok()?)
}
