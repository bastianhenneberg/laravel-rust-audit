//! The audit log's tools for MCP clients, on laravel-rust-mcp-access: the same as the pages, through the same
//! functions, for the same people.
//!
//! Each tool first asks the application whether the caller's person may read the log, and answers "not found" to anyone
//! who may not, before it reads its arguments. An agent, which calls without a token, reads it only where the
//! application says so, and is told otherwise. Both tools only read.

use std::marker::PhantomData;
use std::sync::Arc;

use laravel::lang;
use laravel::model::Model;
use laravel::prelude::*;
pub use laravel_rust_mcp_access::CalledBy;
use laravel_rust_mcp_access::{Agent, Called, Effect, Holder, McpHolder, McpRequest, SwitchedOn, Tool, arguments};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::Subject;
use crate::actor::{Actor, act_as};
use crate::entry::kind_fault;
use crate::listing::{self, AuditFilter, Hidden};
use crate::shown::{self, Choice, ShownEntry};
use crate::viewer::{AGENTS_KEPT_OUT, AuditTerm, AuditViewer, allowed};

/// A holder of MCP tokens who may be someone the log asks: the application's user behind a token or an agent.
///
/// ```no_run
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/auditable.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/viewer.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
/// # use laravel_rust_audit::Subject;
/// use laravel_rust_audit::mcp::{AuditHolder, CalledBy};
///
/// impl AuditHolder for User {
///     type Viewer = User;
///
///     fn audit_viewer(&self) -> Option<&User> {
///         Some(self)
///     }
///
///     fn hidden_through(&self, _: CalledBy<'_>) -> impl Future<Output = laravel::Result<Vec<Subject>>> + Send {
///         std::future::ready(Ok(Vec::new()))
///     }
/// }
/// # fn main() {}
/// ```
pub trait AuditHolder: McpHolder {
    /// The application's user, whom the log asks whether they may read it.
    type Viewer: AuditViewer;

    /// The person behind the call; none for a holder who is no person, such as a service account, whom the tools
    /// answer "not found".
    fn audit_viewer(&self) -> Option<&Self::Viewer>;

    /// Whether `agent`, which acts as the holder without a token, may read the log as far as the person may. No unless
    /// the application says so: the tools then answer that agents may not, rather than "not found", so that the agent
    /// can tell its person. Asked on each call of a tool, after whether the person may read the log.
    ///
    /// ```no_run
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/auditable.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/viewer.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
    /// # use laravel_rust_audit::Subject;
    /// # use laravel_rust_audit::mcp::{AuditHolder, CalledBy};
    /// # use laravel_rust_mcp_access::Agent;
    /// # impl AuditHolder for User {
    /// #     type Viewer = User;
    /// #     fn audit_viewer(&self) -> Option<&User> { Some(self) }
    /// #     async fn hidden_through(&self, _: CalledBy<'_>) -> laravel::Result<Vec<Subject>> { Ok(Vec::new()) }
    /// async fn agent_may_read_audit(&self, agent: &Agent) -> laravel::Result<bool> {
    ///     Ok(agent.principal() == "person")
    /// }
    /// # }
    /// # fn main() {}
    /// ```
    fn agent_may_read_audit(&self, _agent: &Agent) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(Ok(false))
    }

    /// The accounts and records whose entries a client doesn't see besides those the person doesn't see anyway, by
    /// who [called](CalledBy), as when the application holds a token to less than its holder reaches. The tools
    /// leave out both: what [`AuditViewer::hidden_in_audit`] names, which they ask themselves, and this. Asked once on
    /// each call of a tool; required, so that each application decides what its tokens and agents see, as
    /// `McpHolder::may_reach` decides what they reach.
    ///
    /// ```no_run
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/auditable.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/viewer.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
    /// # use laravel::prelude::*;
    /// # use laravel_rust_mcp_access::McpArea;
    /// # use laravel_rust_audit::Subject;
    /// # use laravel_rust_audit::mcp::{AuditHolder, CalledBy};
    /// # impl AuditHolder for User {
    /// #     type Viewer = User;
    /// #     fn audit_viewer(&self) -> Option<&User> { Some(self) }
    /// async fn hidden_through(&self, called_by: CalledBy<'_>) -> laravel::Result<Vec<Subject>> {
    ///     let administers = match called_by {
    ///         CalledBy::Token(token) => token.can(Area::Administration.ability()),
    ///         CalledBy::Agent(_) => false,
    ///     };
    ///     if administers {
    ///         return Ok(Vec::new());
    ///     }
    ///     let others = User::query().filter(User::is_super_admin.eq(true) & User::id.ne(self.id)).get().await?;
    ///     Ok(others.iter().map(Subject::of).collect())
    /// }
    /// # }
    /// # fn main() {}
    /// ```
    fn hidden_through(&self, called_by: CalledBy<'_>) -> impl Future<Output = laravel::Result<Vec<Subject>>> + Send;

    /// The kinds of records whose entries a client doesn't see at all, by who [called](CalledBy): an entry about a
    /// record of one of them, or one an account of one of them made, is left out by the tools, however many there are.
    /// Name a kind here rather than each of its records in [`hidden_through`](AuditHolder::hidden_through), as when a
    /// token doesn't reach the area of the application that kind belongs to. Asked once on each call of a tool; none by
    /// default.
    ///
    /// ```no_run
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/auditable.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/viewer.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
    /// # #[laravel::model::model] struct Note { id: i64, title: String }
    /// # use laravel::prelude::*;
    /// # use laravel_rust_mcp_access::McpArea;
    /// # use laravel_rust_audit::Subject;
    /// # use laravel_rust_audit::mcp::{AuditHolder, CalledBy, Kind};
    /// # impl AuditHolder for User {
    /// #     type Viewer = User;
    /// #     fn audit_viewer(&self) -> Option<&User> { Some(self) }
    /// #     async fn hidden_through(&self, _: CalledBy<'_>) -> laravel::Result<Vec<Subject>> { Ok(Vec::new()) }
    /// fn hidden_kinds_through(&self, called_by: CalledBy<'_>) -> Vec<Kind> {
    ///     match called_by {
    ///         CalledBy::Token(token) if token.can(Area::Notes.ability()) => Vec::new(),
    ///         CalledBy::Token(_) | CalledBy::Agent(_) => vec![Kind::of::<Note>(), Kind::named("module")],
    ///     }
    /// }
    /// # }
    /// # fn main() {}
    /// ```
    fn hidden_kinds_through(&self, _called_by: CalledBy<'_>) -> Vec<Kind> {
        Vec::new()
    }

    /// A tool's description in the holder's language: as the person's `translate` says it, or in the request's.
    fn describe(&self, term: AuditTerm<'_>) -> String {
        match self.audit_viewer() {
            Some(viewer) => viewer.translate(term),
            None => term.translated(),
        }
    }
}

/// A kind of record the log's tools can leave out for a client, through [`AuditHolder::hidden_kinds_through`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Kind(&'static str);

impl Kind {
    /// The kind of the model `M`, by its morph name, as the log names its records.
    #[must_use]
    pub fn of<M: Model>() -> Self {
        Self(M::META.morph)
    }

    /// A kind that is no model, which the application names itself, as in [`Subject::named`], such as `module`. Take a
    /// model's kind from [`Kind::of`], which the compiler checks. `guest`, `console`, `schedule` and `system` are what
    /// an entry stores for an actor who is no account: naming one hides everything guests, commands, scheduled tasks or
    /// the system did.
    #[must_use]
    pub fn named(kind: &'static str) -> Self {
        Self(kind)
    }

    /// The kind's name, such as `note`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        self.0
    }
}

/// `tools`, each naming the holder, with the token or the agent it is called through, as who acts before it runs.
///
/// What a tool changes is so written to the log as theirs rather than as a guest's. Hand every tool of the
/// application through it, those of its entrances too.
///
/// ```no_run
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/auditable.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/viewer.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
/// # use laravel_rust_mcp_access::McpAccessServiceProvider;
/// # fn example(tools: Vec<std::sync::Arc<dyn laravel_rust_mcp_access::Tool<User>>>) { let _ =
/// McpAccessServiceProvider::new(laravel_rust_audit::mcp::attributed(tools))
/// # ; }
/// # fn main() {}
/// ```
#[must_use]
pub fn attributed<H: McpHolder>(tools: Vec<Arc<dyn Tool<H>>>) -> Vec<Arc<dyn Tool<H>>> {
    tools
        .into_iter()
        .map(|tool| Arc::new(Attributed(tool)) as Arc<dyn Tool<H>>)
        .collect()
}

struct Attributed<H: McpHolder>(Arc<dyn Tool<H>>);

impl<H: McpHolder> Tool<H> for Attributed<H> {
    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn area(&self) -> H::Area {
        self.0.area()
    }

    fn effect(&self) -> Effect {
        self.0.effect()
    }

    fn description(&self, user: &H) -> String {
        self.0.description(user)
    }

    fn input_schema(&self) -> Map<String, Value> {
        self.0.input_schema()
    }

    fn is_switched_on(&self) -> SwitchedOn<'_> {
        self.0.is_switched_on()
    }

    fn call<'a>(&'a self, user: &'a H, arguments: Value, request: &'a McpRequest) -> Called<'a> {
        match caller(user, request) {
            Ok(actor) => act_as(&actor),
            Err(error) => return Box::pin(std::future::ready(Err(error))),
        }
        self.0.call(user, arguments, request)
    }
}

/// `user` as who acts, with the token or the agent `request` came through.
fn caller<H: McpHolder>(user: &H, request: &McpRequest) -> laravel::Result<Actor> {
    Ok(match request.called_by() {
        CalledBy::Token(token) => Actor::token(
            token.holder_type.clone(),
            token.holder_id,
            user.holder_name(),
            token.id,
            token.name.clone(),
        ),
        CalledBy::Agent(agent) => {
            let holder = Holder::of(user)?;
            Actor::agent(
                holder.kind,
                holder.id,
                user.holder_name(),
                agent.principal(),
                agent.session().map(str::to_owned),
            )
        }
    })
}

/// The log's tools, `audit_entries_list` and `audit_entry_show`, in `area` of the application. Put them in an area
/// only the people who may read the log reach, so that nobody else sees them listed.
#[must_use]
pub fn tools<H: AuditHolder>(area: H::Area) -> Vec<Arc<dyn Tool<H>>> {
    [Action::List, Action::Show]
        .into_iter()
        .map(|action| {
            Arc::new(AuditTool::<H> {
                action,
                area,
                holder: PhantomData,
            }) as Arc<dyn Tool<H>>
        })
        .collect()
}

#[derive(Clone, Copy)]
enum Action {
    List,
    Show,
}

impl Action {
    fn name(self) -> &'static str {
        match self {
            Action::List => "audit_entries_list",
            Action::Show => "audit_entry_show",
        }
    }

    fn schema(self) -> Value {
        match self {
            Action::List => json!({
                "type": "object",
                "properties": {
                    "subject": { "type": "string", "description": "`kind:key`, such as `user:5`" },
                    "actor": {
                        "type": "string",
                        "description": "`kind:id` such as `user:5`, or `guest`, `console`, `schedule` or `system`",
                    },
                    "action": { "type": "string" },
                    "batch": {
                        "type": "string",
                        "description": "the `batch.id` of an entry: every entry of one change of many records",
                    },
                    "from": { "type": "string", "format": "date" },
                    "to": { "type": "string", "format": "date" },
                    "cursor": { "type": "string" },
                },
            }),
            Action::Show => json!({
                "type": "object",
                "properties": { "id": { "type": "integer", "minimum": 1 } },
                "required": ["id"],
            }),
        }
    }

    /// Asks for the right first, then whether an agent may use it, then reads the arguments, then does what the page
    /// does, without what the holder keeps from the token or the agent.
    async fn run<H: AuditHolder>(self, holder: &H, input: Value, request: &McpRequest) -> laravel::Result<Value> {
        let viewer = holder.audit_viewer().or_abort(404)?;
        allowed(viewer).await?;
        let called_by = request.called_by();
        if let CalledBy::Agent(agent) = called_by
            && !holder.agent_may_read_audit(agent).await?
        {
            return Err(laravel::abort_with(403, lang::get!(AGENTS_KEPT_OUT)));
        }
        match self {
            Action::List => {
                let filter: AuditFilter = arguments(input).await?;
                let hidden = hidden(holder, viewer, called_by).await?;
                let found = listing::listed(&filter, &hidden).await?;
                let next = found.next_cursor();
                answer(&Listed {
                    entries: found
                        .into_items()
                        .into_iter()
                        .map(|entry| ShownEntry::of(viewer, entry, None))
                        .collect(),
                    next,
                    query: filter.understood(),
                    actions: shown::actions(viewer).await?,
                })
            }
            Action::Show => {
                let entry: Entry = arguments(input).await?;
                let hidden = hidden(holder, viewer, called_by).await?;
                let found = listing::found(entry.id.unwrap_or_default(), &hidden).await?;
                answer(&ShownEntry::of(viewer, found, None))
            }
        }
    }
}

struct AuditTool<H: McpHolder> {
    action: Action,
    area: H::Area,
    holder: PhantomData<fn() -> H>,
}

impl<H: AuditHolder> Tool<H> for AuditTool<H> {
    fn name(&self) -> &'static str {
        self.action.name()
    }

    fn area(&self) -> H::Area {
        self.area
    }

    fn effect(&self) -> Effect {
        Effect::Reads
    }

    fn description(&self, user: &H) -> String {
        user.describe(AuditTerm::Tool(self.action.name()))
    }

    fn input_schema(&self) -> Map<String, Value> {
        match self.action.schema() {
            // It names every field the tool takes, and the server refuses a call with any other.
            Value::Object(mut schema) => {
                schema.insert("additionalProperties".to_owned(), Value::Bool(false));
                schema
            }
            _ => Map::new(),
        }
    }

    fn call<'a>(&'a self, user: &'a H, arguments: Value, request: &'a McpRequest) -> Called<'a> {
        Box::pin(self.action.run(user, arguments, request))
    }

    fn is_switched_on(&self) -> SwitchedOn<'_> {
        Box::pin(crate::is_active())
    }
}

/// A page of entries for a client: the cursor of the next page instead of a link, which leads nowhere for it.
#[derive(Serialize)]
struct Listed {
    entries: Vec<ShownEntry>,
    next: Option<String>,
    query: listing::Understood,
    actions: Vec<Choice>,
}

/// The entry a tool shows.
#[laravel::input]
struct Entry {
    #[validate(required, min_value(1))]
    id: Option<i64>,
}

/// What a client doesn't see: what the person doesn't see, and what the holder keeps from the token or the agent that
/// called.
///
/// A kind that can't name one fails the call rather than hide nothing.
async fn hidden<H: AuditHolder>(holder: &H, viewer: &H::Viewer, called_by: CalledBy<'_>) -> laravel::Result<Hidden> {
    let mut subjects = viewer.hidden_in_audit().await?;
    subjects.extend(holder.hidden_through(called_by).await?);
    let kinds: Vec<&'static str> = holder
        .hidden_kinds_through(called_by)
        .into_iter()
        .map(Kind::as_str)
        .collect();
    for kind in &kinds {
        if let Some(fault) = kind_fault(kind) {
            return Err(laravel::Error::msg(format!("the hidden audit kind `{kind}` {fault}")));
        }
    }

    Ok(Hidden { subjects, kinds })
}

fn answer(value: &impl Serialize) -> laravel::Result<Value> {
    Ok(serde_json::to_value(value)?)
}
