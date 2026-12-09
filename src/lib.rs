//! An audit log for Laravel for Rust applications: who changed what on which record, when, with the old and new
//! values.
//!
//! Early release: the API may still change before 1.0. Versions follow semver, so a change that breaks your code
//! comes with a new minor version (0.x) and a note in CHANGELOG.md. It is already in use in a real application.
//! Report vulnerabilities privately as described in [SECURITY.md].
//!
//! [SECURITY.md]: https://github.com/bastianhenneberg/laravel-rust-audit/blob/main/SECURITY.md
//!
//! The log watches the models an application names and writes an entry inside the transaction that changes them:
//! inside `db::transaction`, a change and its entry are kept or rolled back together; outside one the change is
//! stored first. What isn't a model write, such as a setting or a write that skips model events, the application
//! writes with [`audit`]. Entries name who acted ([`Actor`]), keep only the columns the model names, and are kept for
//! 365 days unless the application chooses otherwise.
//!
//! ```ignore
//! use laravel::prelude::*;
//! use laravel_rust_audit::AuditServiceProvider;
//!
//! Application::configure().with_providers(|providers| {
//!     providers.add(
//!         AuditServiceProvider::<User>::new()
//!             .audit::<User>()
//!             .actions(&[MODULE_SWITCHED]),
//!     );
//! });
//! ```
#![warn(
    missing_docs,
    missing_debug_implementations,
    clippy::clone_on_ref_ptr,
    clippy::missing_errors_doc,
    clippy::must_use_candidate
)]

mod action;
mod actor;
mod auditable;
mod commands;
mod entry;
pub mod http;
mod listing;
#[cfg(feature = "mcp")]
pub mod mcp;
mod menu;
mod record;
mod settings;
#[cfg(any(feature = "ui", feature = "mcp"))]
mod shown;
mod stored;
mod switch;
#[cfg(all(test, feature = "typescript", feature = "ui"))]
mod typescript;
#[cfg(feature = "ui")]
mod ui;
mod viewer;

use std::marker::PhantomData;

use laravel::auth::Authenticate;
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;
use laravel::prelude::*;

pub use action::Action;
pub use actor::{Actor, act_as};
pub use auditable::{Auditable, Audited};
pub use entry::{AuditEntry, FieldChange, Subject};
pub use listing::{AuditFilter, PER_PAGE, find, list};
pub use menu::{MenuItem, menu};
pub use record::{NewEntry, PendingEntry, audit, audit_deleted, audit_read, audit_updated};
pub use switch::{activate, deactivate, is_active};
#[cfg(feature = "ui")]
pub use ui::assert_ui_current;
pub use viewer::{AuditTerm, AuditViewer};

use crate::settings::Settings;

laravel::db::migrations!(fn migrations = "database/migrations");

/// Registers the listeners of one watched model.
type Watch = fn(&mut laravel::event::Dispatcher);

/// Adds the audit log to an application whose user type is `U`: its table, the middleware that notes who acts, the
/// listeners of the models it watches, its commands and its daily pruning.
pub struct AuditServiceProvider<U> {
    settings: Settings,
    declared: Vec<Action>,
    watched: Vec<(&'static str, Watch)>,
    open_secrets: Vec<String>,
    viewer: PhantomData<fn() -> U>,
}

impl<U> AuditServiceProvider<U> {
    /// The log with its defaults: no model watched yet, entries kept for 365 days with the address of the request
    /// they were made in.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Watch `M`: an entry for each create, update and delete, with the columns [`Auditable::audited`] names. A column
    /// recorded with its values whose name marks a secret, such as `api_token`, keeps the application from starting:
    /// it belongs in [`Audited::masked`].
    #[must_use]
    pub fn audit<M: Auditable>(mut self) -> Self {
        let kind = M::META.morph;
        self.open_secrets
            .extend(M::audited().open_secrets().map(|column| format!("{kind}.{column}")));
        self.settings.kinds.insert(M::META.morph);
        self.watched.push((M::META.morph, record::watch::<M>));
        self
    }

    /// The actions the application writes itself with [`audit`], besides the log's own. Each name is checked when the
    /// application boots: well-formed, and declared once.
    #[must_use]
    pub fn actions(mut self, actions: &[Action]) -> Self {
        self.declared.extend_from_slice(actions);
        self.settings.actions.extend(actions.iter().copied());
        self
    }

    /// Keep entries for `age`, at least 30 days; 365 unless set. The log deletes older ones every day.
    #[must_use]
    pub fn keep_for(mut self, age: impl Into<laravel::time::ExactDuration>) -> Self {
        self.settings.keep_for = *age.into();
        self
    }

    /// Prune the log every day at `time`, `HH:MM` in UTC; 03:23 unless set. The package schedules `audit:prune`
    /// itself, on one runner. An invalid time keeps the application from starting.
    #[must_use]
    pub fn prune_daily_at(mut self, time: impl Into<String>) -> Self {
        self.settings.prune_at = time.into();
        self
    }

    /// Keep no address of the request a change was made in; only its id.
    #[must_use]
    pub fn without_ip(mut self) -> Self {
        self.settings.keeps_ip = false;
        self
    }
}

impl<U> Default for AuditServiceProvider<U> {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            declared: Vec::new(),
            watched: Vec::new(),
            open_secrets: Vec::new(),
            viewer: PhantomData,
        }
    }
}

impl<U> std::fmt::Debug for AuditServiceProvider<U> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuditServiceProvider")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

impl<U: AuditViewer> ServiceProvider for AuditServiceProvider<U> {
    fn register(&self, app: &mut Registrar) {
        app.instance(self.settings.clone());
        app.migrations().add(migrations());
        app.discover(env!("CARGO_CRATE_NAME"));
        app.schedule()
            .command("audit:prune")
            .daily_at(&self.settings.prune_at)
            .on_one_runner();
        app.middleware().web(|web| {
            web.append(actor::NoteOrigin);
            web.append(actor::Identify::<U>::new());
        });
        app.middleware().api(|api| {
            api.append(actor::NoteOrigin);
            api.append(actor::Anonymous);
        });
        actor::watch_schedule(app.events());
        for (_, watch) in &self.watched {
            watch(app.events());
        }
    }

    fn boot(&self, _: &Container) -> impl Future<Output = laravel::Result<()>> + Send {
        std::future::ready(
            self.fault()
                .map_or(Ok(()), |fault| Err(laravel::abort_with(500, fault))),
        )
    }
}

impl<U: AuditViewer> AuditServiceProvider<U> {
    /// The first thing wrong with what the application chose, which keeps it from starting.
    fn fault(&self) -> Option<String> {
        if let Some(fault) = entry::actor_kind_fault(U::META.morph) {
            return Some(format!("the audit log's user kind `{}` {fault}", U::META.morph));
        }
        if let Some(column) = self.open_secrets.first() {
            return Some(format!(
                "the audited column `{column}` looks like a secret; record it with `Audited::masked`"
            ));
        }
        let kinds: Vec<&'static str> = self.watched.iter().map(|(kind, _)| *kind).collect();
        self.settings.fault(&self.declared, &kinds)
    }
}

/// The audit log's routes, answered as JSON, and with the `ui` feature as pages to a browser.
///
/// `/audit` (the entries, newest first) and `/audit/{audit_entry}` (one entry). Mount them among the application's
/// web routes under the prefix it chooses. Who may read them, the application answers through
/// [`AuditViewer::may_read_audit`]; to anyone else, and while the log is [switched off](deactivate), they answer
/// `404`.
///
/// ```ignore
/// routing.web(|route| {
///     route.prefix("/admin").group(laravel_rust_audit::routes::<User>);
/// });
/// ```
pub fn routes<U: AuditViewer>(route: &mut Router) {
    route
        .prefix("/audit")
        .middleware(switch::while_switched_on())
        .middleware(Authenticate)
        .middleware(http::MayRead::<U>::new())
        .group(|route| {
            route.get("", http::index::<U>);
            route.get("/{audit_entry}", http::show::<U>);
        });
}
