//! The package's one switch: whether the audit log is there at all.

use laravel::config::features::Store;
use laravel::db::{self, col};
use laravel::feature::{self, Feature, RequireFeature, flag};
use serde_json::json;

use crate::auditable::Recorded;
use crate::entry::{self, FieldChange};
use crate::{Action, Subject};

/// The switch for the audit log, stored application-wide under `audit`, on until switched off.
///
/// Off, the log is gone: its routes answer `404`, [`menu`](crate::menu) lists nothing, its MCP tools are missing, and
/// nothing is recorded. The entries written before stay and are there again once it is back on. Switching it off
/// leaves a gap in the log, so the switch itself is never silent: switch it with [`activate`] and [`deactivate`],
/// which write who switched and when, the last entry before the gap and the first after it.
#[flag(name = "audit")]
pub(crate) fn switched_on() -> bool {
    true
}

/// Switch the audit log on, and note who did: the first entry after the gap.
///
/// # Errors
///
/// When the switch can't be stored or the entry can't be written.
pub async fn activate() -> laravel::Result<()> {
    switch(true).await
}

/// Switch the audit log off, and note who did: the last entry before nothing is recorded.
///
/// # Errors
///
/// When the switch can't be stored or the entry can't be written.
pub async fn deactivate() -> laravel::Result<()> {
    switch(false).await
}

/// Whether the audit log is switched on, as stored.
///
/// # Errors
///
/// When the switch can't be read.
pub async fn is_active() -> laravel::Result<bool> {
    feature::active(switched_on).await
}

/// Stores the switch and its entry in one transaction, deciding on the switch as read under its lock: of two that
/// switch at once, the second finds it done and writes nothing.
async fn switch(on: bool) -> laravel::Result<()> {
    // The first check stores the switch, so there is a row to lock.
    let checked = is_active().await?;
    let connection = &laravel::config().features.connection;
    let connection = connection
        .as_deref()
        .map_or_else(db::default_connection, db::connection)?;

    connection
        .transaction(async |_| {
            let was = locked().await?.unwrap_or(checked);
            if was == on {
                return Ok(());
            }
            // The switch last: this context remembers it once it is stored, also when the transaction rolls back.
            let changes = vec![FieldChange::of(
                "active",
                Recorded::Set {
                    old: Some(json!(was)),
                    new: Some(json!(on)),
                },
            )];
            let subject = Subject::named("feature", <switched_on as Feature>::NAME);
            entry::write_while_off_too(Action::SWITCHED, subject, changes).await?;
            if on {
                feature::activate(switched_on).await
            } else {
                feature::deactivate(switched_on).await
            }
        })
        .await
}

/// The switch as stored now, its row locked until the transaction ends. The framework's own checks remember the
/// switch for the whole request, and lock nothing. None where the application keeps its features outside a database,
/// which has no lock to take.
async fn locked() -> laravel::Result<Option<bool>> {
    let features = &laravel::config().features;
    if features.store != Store::Database {
        return Ok(None);
    }
    let stored: Option<String> = db::table(features.table.as_str())
        .when_some(features.connection.clone(), db::Builder::connection)
        .filter(col("name").eq(<switched_on as Feature>::NAME))
        .lock_for_update()
        .value("value")
        .await?;
    Ok(stored.map(|stored| stored == "true"))
}

/// Lets the log's routes answer while it is switched on, and `404` otherwise.
pub(crate) fn while_switched_on() -> RequireFeature<switched_on> {
    RequireFeature::new(switched_on).otherwise(async || laravel::abort(404))
}
