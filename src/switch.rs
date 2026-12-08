//! The package's one switch: whether the audit log is there at all.

use laravel::feature::{self, RequireFeature, flag};

use crate::{Action, Subject, audit};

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

async fn switch(on: bool) -> laravel::Result<()> {
    let was = is_active().await?;
    if was == on {
        return Ok(());
    }
    let switched = || {
        audit(Action::SWITCHED)
            .on(Subject::named("feature", <switched_on as feature::Feature>::NAME))
            .changed("active", was, on)
    };
    // The entry is written while the log is on: before switching it off, after switching it on...
    if on {
        feature::activate(switched_on).await?;
        switched().await
    } else {
        switched().await?;
        feature::deactivate(switched_on).await
    }
}

/// Lets the log's routes answer while it is switched on, and `404` otherwise.
pub(crate) fn while_switched_on() -> RequireFeature<switched_on> {
    RequireFeature::new(switched_on).otherwise(async || laravel::abort(404))
}
