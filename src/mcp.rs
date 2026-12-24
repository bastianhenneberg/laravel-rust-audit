//! The audit log's tools for MCP clients, on laravel-rust-mcp-access: the same as the pages, through the same
//! functions, for the same people.
//!
//! Each tool first asks the application whether the token's holder may read the log, and answers "not found" to anyone
//! who may not, before it reads its arguments. Both tools only read.

use std::marker::PhantomData;
use std::sync::Arc;

use laravel::model::Model;
use laravel::prelude::*;
use laravel_rust_api_tokens::ApiToken;
use laravel_rust_mcp_access::{Called, Effect, McpHolder, McpRequest, SwitchedOn, Tool, arguments};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::Subject;
use crate::actor::{Actor, act_as};
use crate::entry::kind_fault;
use crate::listing::{self, AuditFilter, Hidden};
use crate::shown::{self, Choice, ShownEntry};
use crate::viewer::{AuditTerm, AuditViewer, allowed};

/// A holder of MCP tokens who may be someone the log asks: the application's user behind a token.
///
/// ```no_run
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/auditable.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/viewer.rs"));
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
/// # use laravel_rust_api_tokens::ApiToken;
/// # use laravel_rust_audit::Subject;
/// use laravel_rust_audit::mcp::AuditHolder;
///
/// impl AuditHolder for User {
///     type Viewer = User;
///
///     fn audit_viewer(&self) -> Option<&User> {
///         Some(self)
///     }
///
///     fn hidden_through(&self, _: &ApiToken) -> impl Future<Output = laravel::Result<Vec<Subject>>> + Send {
///         std::future::ready(Ok(Vec::new()))
///     }
/// }
/// # fn main() {}
/// ```
pub trait AuditHolder: McpHolder {
    /// The application's user, whom the log asks whether they may read it.
    type Viewer: AuditViewer;

    /// The person behind the token; none for a holder who is no person, such as a service account, whom the tools
    /// answer "not found".
    fn audit_viewer(&self) -> Option<&Self::Viewer>;

    /// The accounts and records whose entries a client with `token` doesn't see besides those the person doesn't see
    /// anyway, as when the application holds a token to less than its holder reaches. The tools leave out both: what
    /// [`AuditViewer::hidden_in_audit`] names, which they ask themselves, and this. Asked once on each call of a tool;
    /// required, so that each application decides what its tokens see, as `McpHolder::may_reach` decides what they
    /// reach.
    ///
    /// ```no_run
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/auditable.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/viewer.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
    /// # use laravel::prelude::*;
    /// # use laravel_rust_api_tokens::ApiToken;
    /// # use laravel_rust_mcp_access::McpArea;
    /// # use laravel_rust_audit::Subject;
    /// # use laravel_rust_audit::mcp::{AuditHolder, Kind};
    /// # impl AuditHolder for User {
    /// #     type Viewer = User;
    /// #     fn audit_viewer(&self) -> Option<&User> { Some(self) }
    /// fn hidden_through(&self, token: &ApiToken) -> impl Future<Output = laravel::Result<Vec<Subject>>> + Send {
    ///     async move {
    ///         if token.can(Area::Administration.ability()) {
    ///             return Ok(Vec::new());
    ///         }
    ///         let others = User::query().filter(User::is_super_admin.eq(true) & User::id.ne(self.id)).get().await?;
    ///         Ok(others.iter().map(Subject::of).collect())
    ///     }
    /// }
    /// # }
    /// # fn main() {}
    /// ```
    fn hidden_through(&self, token: &ApiToken) -> impl Future<Output = laravel::Result<Vec<Subject>>> + Send;

    /// The kinds of records whose entries a client with `token` doesn't see at all: an entry about a record of one of
    /// them, or one an account of one of them made, is left out by the tools, however many there are. Name a kind here
    /// rather than each of its records in [`hidden_through`](AuditHolder::hidden_through), as when a token doesn't
    /// reach the area of the application that kind belongs to. Asked once on each call of a tool; none by default.
    ///
    /// ```no_run
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/auditable.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/viewer.rs"));
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
    /// # #[laravel::model::model] struct Note { id: i64, title: String }
    /// # use laravel::prelude::*;
    /// # use laravel_rust_api_tokens::ApiToken;
    /// # use laravel_rust_mcp_access::McpArea;
    /// # use laravel_rust_audit::Subject;
    /// # use laravel_rust_audit::mcp::{AuditHolder, Kind};
    /// # impl AuditHolder for User {
    /// #     type Viewer = User;
    /// #     fn audit_viewer(&self) -> Option<&User> { Some(self) }
    /// #     async fn hidden_through(&self, _: &ApiToken) -> laravel::Result<Vec<Subject>> { Ok(Vec::new()) }
    /// fn hidden_kinds_through(&self, token: &ApiToken) -> Vec<Kind> {
    ///     if token.can(Area::Notes.ability()) {
    ///         return Vec::new();
    ///     }
    ///     vec![Kind::of::<Note>(), Kind::named("module")]
    /// }
    /// # }
    /// # fn main() {}
    /// ```
    fn hidden_kinds_through(&self, _token: &ApiToken) -> Vec<Kind> {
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

/// A kind of record the log's tools can leave out for a token, through [`AuditHolder::hidden_kinds_through`].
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

/// `tools`, each naming the token's holder and the token as who acts before it runs.
///
/// What a tool changes is so written to the log as theirs rather than as a guest's. Hand every tool of the
/// application through it.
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
        let token = request.token();
        act_as(&Actor::token(
            token.holder_type.clone(),
            token.holder_id,
            user.holder_name(),
            token.id,
            token.name.clone(),
        ));
        self.0.call(user, arguments, request)
    }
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

    /// Asks for the right first, then reads the arguments, then does what the page does, without what the token keeps
    /// from its holder.
    async fn run<H: AuditHolder>(self, holder: &H, input: Value, token: &ApiToken) -> laravel::Result<Value> {
        let viewer = holder.audit_viewer().or_abort(404)?;
        allowed(viewer).await?;
        match self {
            Action::List => {
                let filter: AuditFilter = arguments(input).await?;
                let hidden = hidden(holder, viewer, token).await?;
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
                let hidden = hidden(holder, viewer, token).await?;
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
            Value::Object(schema) => schema,
            _ => Map::new(),
        }
    }

    fn call<'a>(&'a self, user: &'a H, arguments: Value, request: &'a McpRequest) -> Called<'a> {
        Box::pin(self.action.run(user, arguments, request.token()))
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

/// What a client with `token` doesn't see: what the person doesn't see, and what the token keeps from them besides.
///
/// A kind that can't name one fails the call rather than hide nothing.
async fn hidden<H: AuditHolder>(holder: &H, viewer: &H::Viewer, token: &ApiToken) -> laravel::Result<Hidden> {
    let mut subjects = viewer.hidden_in_audit().await?;
    subjects.extend(holder.hidden_through(token).await?);
    let kinds: Vec<&'static str> = holder
        .hidden_kinds_through(token)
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
