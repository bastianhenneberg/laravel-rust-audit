//! The package's page for the application's menu, as data: where it shows up is the application's decision.

use laravel::feature::Feature;
use laravel::prelude::*;
pub use laravel_rust_support::MenuItem;

use crate::AuditViewer;

/// The pages of the package for viewers of type `U`, in menu order: the log's entries.
///
/// Show it to whom [`may_read_audit`](crate::AuditViewer::may_read_audit) says yes: everyone else gets `404` there.
/// None while the log is [switched off](crate::deactivate).
///
/// # Errors
///
/// When the switch can't be read, or [`routes`](crate::routes) aren't mounted.
pub async fn menu<U: AuditViewer>() -> laravel::Result<Vec<MenuItem>> {
    if !crate::is_active().await? {
        return Ok(Vec::new());
    }

    Ok(vec![MenuItem::new(
        "audit.title",
        route!(crate::http::index::<U>)?,
        <crate::switch::switched_on as Feature>::NAME,
    )])
}
