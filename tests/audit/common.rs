//! A small application with the audit log watching its users, its pages under `/admin`, and accounts of which
//! administrators may read it.

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use laravel::auth::{Authenticatable, RememberToken};
use laravel::config::database::ConnectionConfig;
use laravel::db::{self, AssertSqlSafe, Driver};
use laravel::foundation::ApplicationBuilder;
use laravel::hash::PasswordHash;
#[cfg(feature = "ui")]
use laravel::inertia;
use laravel::model::{self, create, model, update};
use laravel::queue::{Queueable, job};
use laravel::testing::prelude::*;
#[cfg(feature = "ui")]
use laravel::view::Html;

use laravel_rust_audit::{Action, AuditServiceProvider, AuditTerm, AuditViewer, Auditable, Audited, Subject, audit};

laravel::db::migrations!(fn migrations = "tests/migrations");

/// An action of the application's own, declared to the log.
pub const MODULE_SWITCHED: Action = Action::new("modules.switched");

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[default]
    pub is_admin: bool,
    /// A column the log doesn't watch.
    pub note: Option<String>,
}

impl Auditable for User {
    fn audit_label(&self) -> String {
        self.name.clone()
    }

    fn audited() -> Audited<Self> {
        Audited::columns()
            .column(User::name)
            .column(User::email)
            .column(User::is_admin)
            .masked(User::password)
    }
}

impl AuditViewer for User {
    fn may_read_audit(&self) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(Ok(self.is_admin))
    }

    /// Accounts noted as hidden are hidden from everyone but themselves.
    fn hidden_in_audit(&self) -> impl Future<Output = laravel::Result<Vec<Subject>>> + Send {
        let id = self.id;
        async move {
            let hidden = User::query()
                .filter(User::note.eq("hidden") & User::id.ne(id))
                .get()
                .await?;
            Ok(hidden.iter().map(Subject::of).collect())
        }
    }

    /// A value stored as a key and a name of the context, said in words; the rest as the log says it.
    fn translate(&self, term: AuditTerm<'_>) -> String {
        match term {
            AuditTerm::Value { value: "read_only", .. } => "Read only".to_owned(),
            AuditTerm::Context("batch_id") => "Batch".to_owned(),
            other => other.translated(),
        }
    }
}

impl User {
    pub async fn admin() -> laravel::Result<Self> {
        create!(User {
            name: "Ada",
            email: "ada@example.com",
            password: "secret",
            is_admin: true
        })
        .await
    }

    /// An administrator the others don't see.
    pub async fn hidden_admin() -> laravel::Result<Self> {
        create!(User {
            name: "Hal",
            email: "hal@example.com",
            password: "secret",
            is_admin: true,
            note: "hidden"
        })
        .await
    }

    pub async fn member() -> laravel::Result<Self> {
        create!(User {
            name: "Bob",
            email: "bob@example.com",
            password: "secret"
        })
        .await
    }
}

pub fn provider() -> AuditServiceProvider<User> {
    AuditServiceProvider::<User>::new()
        .audit::<User>()
        .actions(&[MODULE_SWITCHED])
}

pub fn configure_with(provider: fn() -> AuditServiceProvider<User>) -> ApplicationBuilder {
    wait_for_the_sqlite_connections_of_the_test_before();
    committing(provider).refresh_database()
}

/// laravel-rust 0.5.0 hands a test's copy of an SQLite database to the next test as soon as the test ends, while
/// the thread of its connection is still rolling back and closing. The next test then finds the copy locked at boot
/// ("database is locked" on `DELETE FROM refreshed_database`), most often under load. Each SQLite connection has a
/// thread named `laravel-sqlite` that ends once the connection is closed, so the next test waits for those, ten
/// seconds at most. Remove this and [`close`] once laravel-rust ships rust-framework#1456 (after 0.5.0), which keeps a
/// test's database until its SQLite connections close.
fn wait_for_the_sqlite_connections_of_the_test_before() {
    let give_up_at = Instant::now() + SQLITE_CLOSE_LIMIT;
    while has_open_sqlite_connections() && Instant::now() < give_up_at {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Ends `app` and waits until its SQLite connections are closed, for a test that builds another application after
/// it. Within a test the waiting must not block: `app`'s connections close in a task on the test's own runtime.
pub async fn close(app: Application) {
    drop(app);
    let give_up_at = Instant::now() + SQLITE_CLOSE_LIMIT;
    while has_open_sqlite_connections() && Instant::now() < give_up_at {
        laravel::task::sleep(5.milliseconds()).await;
    }
}

const SQLITE_CLOSE_LIMIT: Duration = Duration::from_secs(10);

/// Whether the tests run on SQLite and a thread of this process named `laravel-sqlite`, one for each open SQLite
/// connection, is still there. Linux lists the threads in `/proc`; elsewhere this finds none, and tests don't wait.
/// On the other databases tests run at the same time, and their connections to `second` aren't the test's to wait
/// for.
fn has_open_sqlite_connections() -> bool {
    if !std::env::var("DATABASE_URL").is_ok_and(|url| url.starts_with("sqlite")) {
        return false;
    }
    let Ok(threads) = std::fs::read_dir("/proc/self/task") else {
        return false;
    };
    threads.flatten().any(|thread| {
        std::fs::read_to_string(thread.path().join("comm")).is_ok_and(|name| name.trim_end() == "laravel-sqlite")
    })
}

/// The application as it runs outside a test: each statement on the database at `DATABASE_URL` commits.
pub fn committing(provider: fn() -> AuditServiceProvider<User>) -> ApplicationBuilder {
    Application::configure()
        // Not the crate's own directory, whose `lang` the application would read as its own: the German texts must
        // come from the package.
        .for_testing(concat!(env!("CARGO_MANIFEST_DIR"), "/tests"))
        .with_migrations(migrations())
        // A database of its own, in memory, for a model stored apart from the log.
        .with_config(|config, _| {
            config.database.add_connection(
                "second",
                ConnectionConfig::new("sqlite:file:audit_tests_second?mode=memory&cache=shared"),
            );
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_providers(move |providers| {
            providers.add(provider());
            // The page types, as an application generates them; the test's own routes aren't the package's.
            #[cfg(feature = "ui")]
            providers.add(laravel_rust_wayfinder::WayfinderServiceProvider::new().except([env!("CARGO_CRATE_NAME")]));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.prefix("/admin").group(laravel_rust_audit::routes::<User>);
                route.post("/rename", rename);
                route.post("/rename-later", rename_later);
                route.post("/join", join);
                route.post("/modules", switch_module);
            });
            routing.api(|route| {
                route.post("/sign-ups", join);
            });
        })
        .with_schedule(|schedule, _| {
            schedule
                .call(promote_everyone)
                .every_minute()
                .name("audit_tests.promote");
        })
        .with_middleware(|middleware, _| {
            #[cfg(feature = "ui")]
            middleware.web(|web| {
                web.append(inertia::middleware(Pages));
            });
            #[cfg(not(feature = "ui"))]
            let _ = middleware;
        })
        .with_envs([("CACHE_STORE", "database"), ("SESSION_DRIVER", "memory")])
}

pub fn configure() -> ApplicationBuilder {
    configure_with(provider)
}

pub fn create() -> Application {
    configure().create()
}

/// The application keeping no addresses.
pub fn create_without_ip() -> Application {
    configure_with(|| provider().without_ip()).create()
}

/// The page around the log's pages, as small as Inertia lets it be.
#[cfg(feature = "ui")]
pub struct Pages;

#[cfg(feature = "ui")]
impl inertia::Middleware for Pages {
    fn root_view(&self, page: &inertia::RootPage<'_>) -> laravel::Result<Html> {
        Ok(Html::raw(format!(
            "<html><head>{}</head><body>{}</body></html>",
            page.head(),
            page.body()
        )))
    }
}

/// The signed-in account renames itself.
async fn rename(user: Authenticated<User>) -> laravel::Result<StatusCode> {
    let mut user = User::clone(&user);
    db::transaction(async |_| update!(user { name: "Ada Lovelace" }).await).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The signed-in account has a job rename it.
async fn rename_later(user: Authenticated<User>) -> laravel::Result<StatusCode> {
    Rename { user_id: user.id }.dispatch().await?;
    Ok(StatusCode::ACCEPTED)
}

#[derive(Queueable)]
pub struct Rename {
    pub user_id: i64,
}

#[job(name = "audit_tests.rename")]
impl Rename {
    async fn handle(self) -> laravel::Result<()> {
        let mut user = User::find_or_fail(self.user_id).await?;
        update!(user { name: "Ada Byron" }).await?;
        Ok(())
    }
}

/// Makes everyone an administrator, as a scheduled task.
async fn promote_everyone() -> laravel::Result<()> {
    for mut user in User::query().get().await? {
        update!(user { is_admin: true }).await?;
    }
    Ok(())
}

/// Someone not signed in creates an account.
async fn join() -> laravel::Result<StatusCode> {
    create!(User {
        name: "Eve",
        email: "eve@example.com",
        password: "secret"
    })
    .await?;
    Ok(StatusCode::CREATED)
}

/// A setting that is no model, written to the log by hand.
async fn switch_module() -> laravel::Result<StatusCode> {
    audit(MODULE_SWITCHED)
        .on(Subject::named("module", "crm").labeled("CRM"))
        .changed("active", false, true)
        .with("api_key", "sk-123")
        .with("reason", "trial")
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The application at `DATABASE_URL`, which only makes and drops a test's [`OwnDatabase`].
pub fn beside_the_test_database() -> Application {
    committing(provider).create()
}

/// Whether the test `name` can't run here, because the tests don't run on PostgreSQL. Says so past the harness's
/// capture, so that a run on another database doesn't pass without anyone seeing it.
pub fn skipped_beside_postgres(name: &str) -> laravel::Result<bool> {
    let skipped = db::default_connection()?.driver() != Driver::Postgres;
    if skipped {
        writeln!(std::io::stderr(), "skipped {name}: it runs on PostgreSQL only")?;
    }
    Ok(skipped)
}

/// A PostgreSQL database of a test's own, named for the process, for what needs each statement to commit: the other
/// tests run in a transaction that never does.
pub struct OwnDatabase {
    name: String,
    pub url: String,
}

impl OwnDatabase {
    pub async fn make(purpose: &str) -> laravel::Result<Self> {
        let name = format!("audit_{purpose}_{}", std::process::id());
        run(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)")).await?;
        run(&format!("CREATE DATABASE {name}")).await?;
        let url = std::env::var("DATABASE_URL").unwrap_or_default();
        // The URL's own database makes way; what follows its path stays.
        let (address, parameters) = url.split_at(url.find('?').unwrap_or(url.len()));
        let server = address.rsplit_once('/').map_or(address, |(server, _)| server);
        let url = format!("{server}/{name}{parameters}");
        Ok(Self { name, url })
    }

    pub async fn drop(self) -> laravel::Result<()> {
        run(&format!("DROP DATABASE IF EXISTS {} WITH (FORCE)", self.name)).await
    }
}

/// The application on an [`OwnDatabase`], reached at `url`, its features in the database as outside a test.
pub fn application_at(url: &str) -> Application {
    committing(provider)
        .with_envs([("DATABASE_URL", url), ("FEATURE_STORE", "database")])
        .create()
}

/// Runs `sql`, a statement on a database's name, which no query can bind.
async fn run(sql: &str) -> laravel::Result<()> {
    db::default_connection()?
        .query(AssertSqlSafe(sql.to_owned()))
        .statement()
        .await?;
    Ok(())
}

/// Counts the queries from now on.
pub fn counting_queries() -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&count);
    db::listen(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    count
}

/// The entries' actions, oldest first, with their subjects as `kind:key`.
pub async fn written() -> laravel::Result<Vec<(String, String)>> {
    let rows: Vec<(String, String, String)> = db::table("audit_entries")
        .select(["action", "subject_type", "subject_id"])
        .order_by("id")
        .get()
        .await?;
    Ok(rows
        .into_iter()
        .map(|(action, kind, key)| (action, format!("{kind}:{key}")))
        .collect())
}

/// The application with the log's tools for MCP clients, in an area every token holder reaches, so that the tools
/// alone keep out whoever may not read the log.
#[cfg(feature = "mcp")]
pub mod mcp {
    use laravel::foundation::ApplicationBuilder;
    use laravel::testing::TestResponse;
    use laravel::testing::prelude::*;
    use laravel_rust_api_tokens::{Abilities, Ability, ApiTokensServiceProvider, HasApiTokens, USER, text};
    use laravel_rust_audit::Subject;
    use laravel_rust_audit::mcp::{AuditHolder, CalledBy, Kind};
    use std::sync::Arc;

    use laravel::model::update;
    use laravel_rust_mcp_access::{
        Access, Agent, Called, Caller, Effect, McpAccessServiceProvider, McpArea, McpEntrance, McpHolder, McpRequest,
        NewToken, Notice, Reach, SwitchedOn, Tool, WRITE, issue,
    };
    use serde_json::{Map, Value};

    use super::{Rename, User, configure};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Audit;

    impl McpArea for Audit {
        const ALL: &'static [Self] = &[Audit];

        fn ability(self) -> Ability {
            const AUDIT: Ability = Ability::new("audit", text!("Audit log")).preselected();
            AUDIT
        }
    }

    impl HasApiTokens for User {
        type Key = i64;

        async fn find_token_holder(kind: &str, id: i64) -> laravel::Result<Option<Self>> {
            if kind != USER {
                return Ok(None);
            }
            User::query().find(id).await
        }

        fn token_holder_id(&self) -> i64 {
            self.id
        }

        fn may_use_tokens(&self) -> impl Future<Output = laravel::Result<bool>> + Send {
            std::future::ready(Ok(true))
        }

        fn may_grant(&self, _: &Ability) -> impl Future<Output = laravel::Result<bool>> + Send {
            std::future::ready(Ok(true))
        }
    }

    impl McpHolder for User {
        type Area = Audit;

        fn holder_name(&self) -> String {
            self.name.clone()
        }

        fn may_use_mcp(&self) -> impl Future<Output = laravel::Result<bool>> + Send {
            std::future::ready(Ok(true))
        }

        fn may_reach(&self, _: Audit, _: Reach<'_>) -> impl Future<Output = laravel::Result<bool>> + Send {
            std::future::ready(Ok(true))
        }

        fn translate(&self, notice: Notice) -> String {
            format!("[{}] {}", notice.key(), notice.english())
        }
    }

    /// Robot stands for a holder who is no person, such as a service account.
    impl AuditHolder for User {
        type Viewer = User;

        fn audit_viewer(&self) -> Option<&User> {
            (self.name != "Robot").then_some(self)
        }

        /// An agent acting for the person reads the log, one doing a job doesn't.
        fn agent_may_read_audit(&self, agent: &Agent) -> impl Future<Output = laravel::Result<bool>> + Send {
            std::future::ready(Ok(agent.principal() == "person"))
        }

        /// A token that only reads stands for an everyday one, held to less than its holder: it doesn't see the
        /// other administrators either, and an agent as little. One that writes keeps nothing from its holder.
        fn hidden_through(
            &self,
            called_by: CalledBy<'_>,
        ) -> impl Future<Output = laravel::Result<Vec<Subject>>> + Send {
            let everyday = !writes(called_by);
            async move {
                if !everyday {
                    return Ok(Vec::new());
                }
                let others = User::query()
                    .filter(User::is_admin.eq(true) & User::id.ne(self.id))
                    .get()
                    .await?;
                Ok(others.iter().map(Subject::of).collect())
            }
        }

        /// An everyday token doesn't see the modules either, nor what a service account did. Typo misspells the second
        /// kind.
        fn hidden_kinds_through(&self, called_by: CalledBy<'_>) -> Vec<Kind> {
            if self.name == "Typo" {
                return vec![Kind::named("module"), Kind::named("Service")];
            }
            if writes(called_by) {
                return Vec::new();
            }
            vec![Kind::named("module"), Kind::named(SERVICE_ACCOUNT)]
        }
    }

    fn writes(called_by: CalledBy<'_>) -> bool {
        match called_by {
            CalledBy::Token(token) => token.can(WRITE),
            CalledBy::Agent(_) => false,
        }
    }

    pub const SERVICE_ACCOUNT: &str = "service_account";

    pub fn configure_mcp() -> ApplicationBuilder {
        configure()
            .with_providers(|providers| {
                providers.add(
                    ApiTokensServiceProvider::new::<User>()
                        .prefix("aud")
                        .abilities(Abilities::new(laravel_rust_mcp_access::abilities::<Audit>())),
                );
                providers.add(McpAccessServiceProvider::new(tools()).entrance::<Agents>());
            })
            .with_routing(|routing, _| {
                routing
                    .api(|route| {
                        laravel_rust_mcp_access::routes::<User>(route);
                        laravel_rust_mcp_access::entrance_routes::<Agents>(route, "/agents/mcp");
                    })
                    .api_prefix("");
            })
    }

    fn tools() -> Vec<Arc<dyn Tool<User>>> {
        let mut tools = laravel_rust_audit::mcp::tools::<User>(Audit);
        tools.push(Arc::new(Promote));
        laravel_rust_audit::mcp::attributed(tools)
    }

    /// Agents of a server the application trusts, each naming the account, whom it acts for and its session in a
    /// header, separated by `;`.
    pub struct Agents;

    impl McpEntrance for Agents {
        type Holder = User;

        const NAME: &'static str = "agents";

        fn tools() -> Vec<Arc<dyn Tool<User>>> {
            let mut tools = tools();
            tools.extend(laravel_rust_audit::mcp::attributed(vec![Arc::new(RenameLater)]));
            tools
        }

        async fn caller(request: &Request) -> laravel::Result<Option<Caller<User>>> {
            let Some((user, agent)) = named(request).await? else {
                return Ok(None);
            };
            Ok(Some(Caller::new(user, agent, Access::ReadWrite)))
        }
    }

    /// The account and the agent the `x-agent` header names, if it does.
    pub async fn named(request: &Request) -> laravel::Result<Option<(User, Agent)>> {
        let Some(header) = request.header("x-agent") else {
            return Ok(None);
        };
        let mut parts = header.split(';');
        let (Some(name), Some(principal)) = (parts.next(), parts.next()) else {
            return Ok(None);
        };
        let agent = match parts.next() {
            Some(session) => Agent::new(principal).in_session(session),
            None => Agent::new(principal),
        };
        let user = User::query().filter(User::name.eq(name)).first().await?;

        Ok(user.map(|user| (user, agent)))
    }

    /// The result of `agent`, as the entrance reads its header, calling `tool` with `arguments`.
    pub async fn call_as_agent(app: &Application, agent: &str, tool: &str, arguments: Value) -> Value {
        let response = app
            .post("/agents/mcp")
            .header("x-agent", agent)
            .header("mcp-protocol-version", "2025-11-25")
            .json(json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": { "name": tool, "arguments": arguments },
            }))
            .await;
        response.assert_ok();
        response.json()["result"].take()
    }

    pub fn create_mcp() -> Application {
        configure_mcp().create()
    }

    /// A tool of the application's own that changes something: the caller becomes an administrator.
    struct Promote;

    impl Tool<User> for Promote {
        fn name(&self) -> &'static str {
            "users_promote_self"
        }

        fn area(&self) -> Audit {
            Audit
        }

        fn effect(&self) -> Effect {
            Effect::Updates
        }

        fn description(&self, _: &User) -> String {
            "Makes the caller an administrator.".to_owned()
        }

        fn input_schema(&self) -> Map<String, Value> {
            Map::from_iter([("type".to_owned(), json!("object"))])
        }

        fn is_switched_on(&self) -> SwitchedOn<'_> {
            Box::pin(laravel::feature::active(promoting))
        }

        fn call<'a>(&'a self, user: &'a User, _: Value, _: &'a McpRequest) -> Called<'a> {
            Box::pin(async move {
                let mut user = user.clone();
                update!(user { is_admin: true }).await?;
                Ok(json!({ "promoted": true }))
            })
        }
    }

    /// A tool that has a job rename the caller.
    struct RenameLater;

    impl Tool<User> for RenameLater {
        fn name(&self) -> &'static str {
            "users_rename_later"
        }

        fn area(&self) -> Audit {
            Audit
        }

        fn effect(&self) -> Effect {
            Effect::Updates
        }

        fn description(&self, _: &User) -> String {
            "Renames the caller, in a job.".to_owned()
        }

        fn input_schema(&self) -> Map<String, Value> {
            Map::from_iter([("type".to_owned(), json!("object"))])
        }

        fn is_switched_on(&self) -> SwitchedOn<'_> {
            Box::pin(laravel::feature::active(promoting))
        }

        fn call<'a>(&'a self, user: &'a User, _: Value, _: &'a McpRequest) -> Called<'a> {
            Box::pin(async move {
                Rename { user_id: user.id }.dispatch().await?;
                Ok(json!({ "queued": true }))
            })
        }
    }

    /// A token of `user` that only reads.
    pub async fn token(user: &User) -> laravel::Result<String> {
        issued(user, Access::Read).await
    }

    /// The switch of a package that would bring [`Promote`]: the log's wrapper keeps it.
    #[laravel::feature::flag(name = "promoting")]
    pub fn promoting() -> bool {
        true
    }

    /// A token of `user` that also writes.
    pub async fn writing_token(user: &User) -> laravel::Result<String> {
        issued(user, Access::ReadWrite).await
    }

    async fn issued(user: &User, access: Access) -> laravel::Result<String> {
        let new = NewToken {
            name: "Laptop".to_owned(),
            access,
            areas: vec![Audit],
            expires_in_days: None,
        };
        Ok(issue(user, new).await?.plain_text_token.expose().to_owned())
    }

    /// A JSON-RPC request as an MCP client sends it.
    pub async fn rpc(app: &Application, token: &str, method: &str, params: Value) -> TestResponse {
        app.post("/mcp")
            .header("authorization", format!("Bearer {token}"))
            .header("mcp-protocol-version", "2025-11-25")
            .json(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
            .await
    }

    /// The result of calling `tool` with `arguments`.
    pub async fn call(app: &Application, token: &str, tool: &str, arguments: Value) -> Value {
        let response = rpc(
            app,
            token,
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        )
        .await;
        response.assert_ok();
        response.json()["result"].take()
    }
}
