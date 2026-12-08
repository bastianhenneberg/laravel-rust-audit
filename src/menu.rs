//! The package's page for the application's menu, as data: where it shows up is the application's decision.

use laravel::feature::Feature;
use laravel::prelude::*;
use serde::Serialize;

use crate::AuditViewer;

/// A page of the package an application may list in its menu.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MenuItem {
    /// The key of its name in the package's wording, `audit.title`.
    pub label: &'static str,
    /// Where it is, as the application mounted [`routes`](crate::routes).
    pub href: String,
    /// The stored name of the flag that switches the log, `audit`.
    pub flag: &'static str,
}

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

    Ok(vec![MenuItem {
        label: "audit.title",
        href: route!(crate::http::index::<U>)?,
        flag: <crate::switch::switched_on as Feature>::NAME,
    }])
}
