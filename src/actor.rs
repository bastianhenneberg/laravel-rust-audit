//! Who made a change, and where the request came from.
//!
//! A middleware in the application's `web` group notes the signed-in account, the request's id and its address in
//! the request's context as hidden values: they reach the entries a request writes, and the jobs it dispatches,
//! without showing up in log lines.

use std::marker::PhantomData;

use laravel::http::{Middleware, Next};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::settings::Settings;
use crate::viewer::AuditViewer;

const ACTOR: &str = "laravel_rust_audit.actor";
const ORIGIN: &str = "laravel_rust_audit.origin";

/// Who made a change.
///
/// There is no "unknown": a request in the `web` group is someone signed in or a guest, and everything outside a
/// request (a console command, a scheduled task, a job dispatched from one) is [`System`](Actor::System), unless the
/// code says otherwise with [`act_as`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Actor {
    /// An account signed in, in the browser.
    Account {
        /// What kind of account, such as `user`.
        kind: String,
        /// Its key.
        id: i64,
        /// Its name at the time.
        name: String,
    },
    /// An account acting through a token, such as an MCP client.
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
    /// Someone not signed in, such as a person registering or resetting their password.
    Guest,
    /// The application itself: a console command, a scheduled task, or a job not dispatched by a request.
    System,
}

impl Actor {
    /// The account behind it, as `kind:id`, the way the log's `actor` filter takes it; none for a guest or the
    /// system.
    #[must_use]
    pub fn reference(&self) -> Option<String> {
        match self {
            Actor::Account { kind, id, .. } | Actor::Token { kind, id, .. } => Some(format!("{kind}:{id}")),
            Actor::Guest | Actor::System => None,
        }
    }
}

/// Have the entries written from here on, in this request, command or job and the jobs it dispatches, name `actor`.
///
/// The log finds who is signed in by itself. A token guard calls this with [`Actor::Token`] once it knows the token,
/// and a console command that acts for someone may name them.
pub fn act_as(actor: &Actor) {
    laravel::context::add_hidden(ACTOR, actor);
}

/// Who acts here: as [`act_as`] said, otherwise [`System`](Actor::System).
pub(crate) fn current() -> Actor {
    laravel::context::get_hidden(ACTOR).unwrap_or(Actor::System)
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

/// Notes who is signed in, before the rest of the `web` group runs. Only there: in the `api` group a guard of its
/// own signs the caller in later, and the code behind it names them with [`act_as`].
pub(crate) struct Identify<U>(PhantomData<fn() -> U>);

impl<U> Identify<U> {
    pub(crate) fn new() -> Self {
        Self(PhantomData)
    }
}

impl<U: AuditViewer> Middleware for Identify<U> {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let actor = match request.user::<U>().await? {
            Some(user) => Actor::Account {
                kind: U::META.morph.to_owned(),
                id: user.auth_id(),
                name: user.audit_label(),
            },
            None => Actor::Guest,
        };
        act_as(&actor);

        Ok(next.run(request).await)
    }
}
