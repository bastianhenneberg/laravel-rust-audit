//! The package's one switch: whether its pages are there. Recording never stops.

use laravel::feature::{self, flag};
use laravel::http::{Middleware, Next};
use laravel::prelude::*;

use crate::{Action, Subject, audit};

/// The switch for the audit log's pages and routes, stored application-wide under `audit`, on until switched off.
///
/// Off, the log's routes answer `404`. Entries are still written: a switch that stopped recording would be the very
/// gap the log exists to close. Switch it with [`activate`] and [`deactivate`], which write an entry themselves.
#[flag(name = "audit")]
pub(crate) fn pages_on() -> bool {
    true
}

/// Switch the audit log's pages on, and note who did.
///
/// # Errors
///
/// When the switch can't be stored or the entry can't be written.
pub async fn activate() -> laravel::Result<()> {
    switch(true).await
}

/// Switch the audit log's pages off, and note who did. Entries are still written.
///
/// # Errors
///
/// When the switch can't be stored or the entry can't be written.
pub async fn deactivate() -> laravel::Result<()> {
    switch(false).await
}

/// Whether the audit log's pages are switched on, as stored.
///
/// # Errors
///
/// When the switch can't be read.
pub async fn is_active() -> laravel::Result<bool> {
    feature::active(pages_on).await
}

async fn switch(on: bool) -> laravel::Result<()> {
    let was = is_active().await?;
    if on {
        feature::activate(pages_on).await?;
    } else {
        feature::deactivate(pages_on).await?;
    }
    if was != on {
        audit(Action::SWITCHED)
            .on(Subject::named("feature", <pages_on as feature::Feature>::NAME))
            .changed("active", was, on)
            .await?;
    }
    Ok(())
}

/// Lets a request through only while the pages are switched on; `404` otherwise.
pub(crate) struct WhileSwitchedOn;

impl Middleware for WhileSwitchedOn {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        laravel::abort_unless(is_active().await?, 404)?;
        Ok(next.run(request).await)
    }
}
