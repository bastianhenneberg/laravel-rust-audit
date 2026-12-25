//! Who made a change, and where the request came from.
//!
//! Middleware in the application's `web` and `api` groups notes the request's id and address in the request's context
//! as hidden values, and in the `web` group the signed-in account: they reach the entries a request writes, and the
//! jobs it dispatches, without showing up in log lines.

use std::marker::PhantomData;

use laravel::event::{Dispatcher, Event};
use laravel::foundation::Host;
use laravel::http::{Middleware, Next};
use laravel::prelude::*;
use laravel::schedule::events::ScheduledTaskStarting;
use serde::{Deserialize, Serialize};

use crate::settings::Settings;
use crate::viewer::AuditViewer;

const ACTOR: &str = "laravel_rust_audit.actor";
const ORIGIN: &str = "laravel_rust_audit.origin";

/// Who made a change.
///
/// There is no "unknown". A request in the `web` group is someone signed in or a guest, one in the `api` group a
/// guest until the code names who calls with [`act_as`], as `mcp::attributed` does for every MCP tool. A
/// scheduled task is [`Schedule`](Actor::Schedule), a console command run by hand
/// [`Console`](Actor::Console), and a job acts as the one who dispatched it. [`System`](Actor::System) is what is left:
/// the server or a queue worker on its own, such as a job nobody dispatched from a request, command or task.
///
/// Build the variants with fields through their functions, such as [`Actor::token`]: they may gain fields.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "AuditActor"))]
#[non_exhaustive]
pub enum Actor {
    /// An account signed in, in the browser.
    #[non_exhaustive]
    Account {
        /// What kind of account, such as `user`.
        kind: String,
        /// Its key.
        id: i64,
        /// Its name at the time.
        name: String,
    },
    /// An account acting through a token, such as an MCP client.
    #[non_exhaustive]
    Token {
        /// What kind of account holds the token, such as `user` or `service_account`.
        kind: String,
        /// The holder's key.
        id: i64,
        /// The holder's name at the time.
        name: String,
        /// The token's key.
        token_id: i64,
        /// The token's name at the time.
        token_name: String,
    },
    /// An agent acting as an account without a token, such as through an entrance of laravel-rust-mcp-access.
    #[non_exhaustive]
    Agent {
        /// What kind of account the agent acts as, such as `user`.
        kind: String,
        /// The account's key.
        id: i64,
        /// The account's name at the time.
        name: String,
        /// Whom it acts for, such as `person` or `job:42`.
        principal: String,
        /// Its session, if it named one.
        session: Option<String>,
    },
    /// Someone not signed in, such as a person registering or resetting their password.
    Guest,
    /// Someone at the console, running a command by hand.
    #[non_exhaustive]
    Console {
        /// The command, such as `audit:disable`, where it is known: the framework doesn't tell which command runs,
        /// so a command names itself with [`Actor::console`].
        command: Option<String>,
    },
    /// The scheduler, running a task.
    #[non_exhaustive]
    Schedule {
        /// The task, as the scheduler names it, such as `audit:prune`.
        task: String,
    },
    /// The application on its own, outside any request, command or task.
    System,
}

impl Actor {
    /// An account signed in, in the browser.
    #[must_use]
    pub fn account(kind: impl Into<String>, id: i64, name: impl Into<String>) -> Self {
        Actor::Account {
            kind: kind.into(),
            id,
            name: name.into(),
        }
    }

    /// The holder of a token, `kind` and `id` as the token names them, such as an MCP client.
    #[must_use]
    pub fn token(
        kind: impl Into<String>,
        id: i64,
        name: impl Into<String>,
        token_id: i64,
        token_name: impl Into<String>,
    ) -> Self {
        Actor::Token {
            kind: kind.into(),
            id,
            name: name.into(),
            token_id,
            token_name: token_name.into(),
        }
    }

    /// An agent acting as the account `kind` and `id` for `principal`, in `session` if it named one.
    #[must_use]
    pub fn agent(
        kind: impl Into<String>,
        id: i64,
        name: impl Into<String>,
        principal: impl Into<String>,
        session: Option<String>,
    ) -> Self {
        Actor::Agent {
            kind: kind.into(),
            id,
            name: name.into(),
            principal: principal.into(),
            session,
        }
    }

    /// Someone running `command` at the console.
    #[must_use]
    pub fn console(command: impl Into<String>) -> Self {
        Actor::Console {
            command: Some(command.into()),
        }
    }

    /// The scheduler, running `task`.
    #[must_use]
    pub fn schedule(task: impl Into<String>) -> Self {
        Actor::Schedule { task: task.into() }
    }

    /// The account behind it, as `kind:id`, the way the log's `actor` filter takes it; none for anyone else.
    #[must_use]
    pub fn reference(&self) -> Option<String> {
        match self {
            Actor::Account { kind, id, .. } | Actor::Token { kind, id, .. } | Actor::Agent { kind, id, .. } => {
                Some(format!("{kind}:{id}"))
            }
            Actor::Guest | Actor::Console { .. } | Actor::Schedule { .. } | Actor::System => None,
        }
    }
}

/// Have the entries written from here on, in this request, command or job and the jobs it dispatches, name `actor`.
///
/// The log finds who is signed in, a guest and a scheduled task by itself. A token guard calls this with
/// [`Actor::token`] once it knows the token, code that let an agent in with [`Actor::agent`], and a console command
/// names itself with [`Actor::console`].
pub fn act_as(actor: &Actor) {
    laravel::context::add_hidden(ACTOR, actor);
}

/// Who acts here: as [`act_as`] said; otherwise someone at the console where no server or worker runs, and the
/// system where one does.
pub(crate) fn current() -> Actor {
    laravel::context::get_hidden(ACTOR).unwrap_or_else(|| match laravel::foundation::host() {
        None => Actor::Console { command: None },
        Some(Host::Command(command)) => Actor::console(command),
        Some(_) => Actor::System,
    })
}

/// Names the scheduler, with the task, as who acts in each task it runs.
pub(crate) fn watch_schedule(events: &mut Dispatcher) {
    events.listen_at_dispatch(|event: Event<ScheduledTaskStarting>| async move {
        act_as(&Actor::schedule(event.task.name.clone()));
    });
}

/// Where the request that makes a change came from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Origin {
    pub(crate) request_id: Option<String>,
    pub(crate) ip: Option<String>,
}

impl Origin {
    pub(crate) fn current() -> Self {
        laravel::context::get_hidden(ORIGIN).unwrap_or_default()
    }
}

/// Notes where a request of the `web` or `api` group came from: its ID, which ties an entry to the request's logs
/// and to what other packages logged about it, and its address, unless the application keeps none.
pub(crate) struct NoteOrigin;

impl Middleware for NoteOrigin {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let keeps_ip = laravel::resolve::<Settings>().await?.keeps_ip;
        let origin = Origin {
            // The framework keeps at most 128 characters of a client's ID, as the column does.
            request_id: request.id().map(str::to_owned),
            ip: keeps_ip.then(|| request.ip().to_string()),
        };
        laravel::context::add_hidden(ORIGIN, &origin);

        Ok(next.run(request).await)
    }
}

/// Notes who is signed in, before the rest of the `web` group runs.
pub(crate) struct Identify<U>(PhantomData<fn() -> U>);

impl<U> Identify<U> {
    pub(crate) fn new() -> Self {
        Self(PhantomData)
    }
}

impl<U: AuditViewer> Middleware for Identify<U> {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let actor = match request.user::<U>().await? {
            Some(user) => Actor::account(U::META.morph, user.auth_id(), user.audit_label()),
            None => Actor::Guest,
        };
        act_as(&actor);

        Ok(next.run(request).await)
    }
}

/// Names a request of the `api` group a guest until the code behind its guard names the token's holder.
pub(crate) struct Anonymous;

impl Middleware for Anonymous {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        act_as(&Actor::Guest);
        Ok(next.run(request).await)
    }
}
