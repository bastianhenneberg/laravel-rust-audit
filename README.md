# Laravel Rust Audit

An audit log for applications built with [Laravel for Rust](https://laravel.com/rust/docs): who changed what on which record, and when, with the old and new value of each column, kept in the application's own database for as long as it chooses.

This is a community package. It is not made, maintained or endorsed by Laravel. Deutsch: [README.de.md](https://github.com/bastianhenneberg/laravel-rust-audit/blob/main/README.de.md).

**Early release.** This package is young, and its API may still change before 1.0. Versions follow semver: a change that breaks your code comes with a new minor version (0.x) and a note in CHANGELOG.md. It is already in use in a real application. Report vulnerabilities privately as described in [SECURITY.md](https://github.com/bastianhenneberg/laravel-rust-audit/blob/main/SECURITY.md).

```rust,no_run
use laravel_rust_audit::AuditServiceProvider;

# fn example() { laravel::Application::configure().with_providers(|providers| {
providers.add(AuditServiceProvider::<User>::new().audit::<User>().audit::<Team>());
# }).with_routing(|routing, _| {
routing.web(|route| route.prefix("/admin").group(laravel_rust_audit::routes::<User>));
# }); }
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# impl laravel_rust_audit::Auditable for User { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# impl laravel_rust_audit::AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) } }
# #[laravel::model::model] struct Team { id: i64, name: String }
# impl laravel_rust_audit::Auditable for Team { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# fn main() {}
```

- **Every watched write, with its transaction.** Creating, updating and deleting a model you name writes an entry inside the transaction that makes the change, so inside `db::transaction` a change and its entry are kept or rolled back together. Wrap writes that must be on record in one (see [Limitations](#limitations)).
- **Only the columns you name.** A model lists the columns that count, by its typed columns, so a misspelled column doesn't compile and a column added later stays out until someone names it. A password goes in as masked: the log keeps that it changed, never what it holds. A column whose name looks like a secret but is recorded with its values keeps the application from starting.
- **Who, not just what.** An entry names the signed-in account, a token and its holder, a guest, the console, a scheduled task or the system, by the name they had then, with the request's ID and address.
- **Your own actions too.** What isn't a model write, such as switching a module on, the application writes with `audit(action)`, its actions declared once and checked when it boots.
- **Kept for a limited time.** 365 days unless you choose otherwise, deleted daily in batches.
- **Your users, your rules.** The log knows nothing of roles: your user type says who may read it. To anyone else its pages and tools answer `404`, before they read any input.
- **Pages, JSON, console and MCP.** The same functions behind the Inertia pages, the JSON answers, the `audit:*` commands and, with `mcp`, the tools for MCP clients.

## Requirements

- Rust 1.99 or newer
- `laravel-rust` 0.3 with a database driver, and the `features` table (`laravel::feature::table!()`), where the log's switch is kept
- PostgreSQL, MySQL 8.4, MariaDB 11.8 or SQLite; the tests run on all four
- With `ui`: [`laravel-rust-wayfinder`](https://crates.io/crates/laravel-rust-wayfinder) 0.3 in the application, for the pages' types

| Feature | Default | What it does |
| --- | --- | --- |
| `ui` | no | The pages, rendered with Inertia, their props typed in Rust for `wayfinder:generate`, and `laravel audit:ui`. Without it the same routes answer JSON. Brings `typescript` along. |
| `mcp` | no | The log's tools for MCP clients, on [`laravel-rust-mcp-access`](https://crates.io/crates/laravel-rust-mcp-access) 0.10, and `mcp::attributed`, which names a token's holder for every tool. |
| `typescript` | no | `ts_rs::TS` for the types the pages show, with an `Audit` prefix (`AuditActor`, `AuditEntry`, …). |

## 1. Install

```sh
cargo add laravel-rust-audit                    # recording, JSON routes, console
cargo add laravel-rust-audit --features ui      # with the pages
cargo add laravel-rust-audit --features ui,mcp  # and the tools for MCP clients
cargo add laravel-rust-audit --features ui,mcp,typescript  # and the page types for your own TypeScript
```

With `ui`, run `laravel audit:ui` afterwards: it writes the pages into `resources/js` (see [Pages](#pages)). They are built from your application's [shadcn/ui](https://ui.shadcn.com) components `badge` and `button`; while one is missing, the command writes nothing and names the ones to add:

```sh
npx shadcn@latest add badge button
```

## 2. Register the provider

```rust,no_run
use laravel::prelude::*;
use laravel_rust_audit::{Action, AuditServiceProvider};

pub const MODULE_SWITCHED: Action = Action::new("modules.switched");

# fn example() {
Application::configure().with_providers(|providers| {
    providers.add(
        AuditServiceProvider::<User>::new()
            .audit::<User>()
            .audit::<Team>()
            .actions(&[MODULE_SWITCHED]),
    );
});
# }
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# impl laravel_rust_audit::Auditable for User { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# impl laravel_rust_audit::AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) } }
# #[laravel::model::model] struct Team { id: i64, name: String }
# impl laravel_rust_audit::Auditable for Team { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# fn main() {}
```

`User` is the user type that reads the log and signs in to the pages.

| Setting | What it does |
| --- | --- |
| `audit::<M>()` | Writes an entry for each create, update and delete of `M`. |
| `actions(&[...])` | The actions your application writes itself with `audit`. Each name is lower-case letters, digits and `_` in parts joined by `.`, declared once, and none of the log's own (`created`, `updated`, `deleted`, `audit.switched`); the application doesn't boot otherwise. |
| `keep_for(duration)` | How long entries are kept, at least 30 days; 365 unless set. |
| `without_ip()` | Keeps no address of the request a change was made in, only its ID. |

The provider adds middleware to the `web` and `api` groups that notes the request's ID and address, and in the `web` group who is signed in; it names a scheduled task's entries after the task; the ID ties an entry to the request's logs and to what other packages, such as laravel-rust-mcp-access, logged about it. It schedules `audit:prune` daily at 03:23 UTC on one runner, or at the time `prune_daily_at("HH:MM")` sets, so run your scheduler as usual.

## 3. Migrate

```sh
laravel migrate
```

This creates `audit_entries`.

## 4. Connect users

Implement `AuditViewer` for your user type. The log asks it first on every page, function and tool, so that losing the right takes effect at once. It takes a user whose id is an `i64` (`Authenticatable<Id = i64>`), as the entries store it: an application from `laravel new --rust` has `u64` ids, which PostgreSQL can't store unsigned anyway, so give the model `i64`:

```rust,no_run
use laravel_rust_audit::{AuditTerm, AuditViewer};
use laravel_rust_localization::trans;

impl AuditViewer for User {
    async fn may_read_audit(&self) -> laravel::Result<bool> {
        self.has_permission(Permission::AuditView).await
    }

    fn translate(&self, term: AuditTerm<'_>) -> String {
        let key = term.key();
        match trans(&key) {
            missing if missing == key => term.english(),
            translated => translated,
        }
    }
}
# mod laravel_rust_localization { pub fn trans(key: &str) -> String { key.to_owned() } }
# enum Permission { AuditView }
# impl User { async fn has_permission(&self, _: Permission) -> laravel::Result<bool> { Ok(true) } }
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# impl laravel_rust_audit::Auditable for User { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# fn main() {}
```

An application that hides some accounts from the others, such as its super admins, says so with `hidden_in_audit`: an entry about one of them, or one an account among them made, is left out of the list and the entry's page for this reader, as if it weren't there; the tools leave it out too, and besides what `AuditHolder::hidden_through` names for their token. The log asks it once on each page; without it nothing is hidden.

```rust,no_run
# use laravel::prelude::*;
# use laravel_rust_audit::{AuditViewer, Subject};
# impl AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) }
fn hidden_in_audit(&self) -> impl Future<Output = laravel::Result<Vec<Subject>>> + Send {
    async move {
        let hidden = User::query().filter(User::is_super_admin.eq(true) & User::id.ne(self.id)).get().await?;
        Ok(hidden.iter().map(Subject::of).collect())
    }
}
# }
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# impl laravel_rust_audit::Auditable for User { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# fn main() {}
```

`translate` gives an action, a kind of record, a column or a tool's description in the reader's language, under the keys `audit.actions.<action>`, `audit.kinds.<kind>`, `audit.fields.<kind>.<field>` and `audit.mcp.<tool>`. Without it the log spells out the names in English: `is_super_admin` becomes `Is super admin`.

Two more terms let an entry keep keys rather than words, so that each reader reads them in their own language, and in the words of today:

- `AuditTerm::Value { kind, field, value }`, for each text value of a column and each text of a list, such as a permission `crm.contacts.view` or a state `read_only`, under `audit.values.<kind>.<field>.<value>`. By default a value is shown as it is stored, as names are; match the term to say the keys you store in words:

  ```rust,no_run
  # use laravel_rust_audit::{AuditTerm, AuditViewer};
  # use laravel_rust_localization::trans;
  # impl AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) }
  fn translate(&self, term: AuditTerm<'_>) -> String {
      // `permission_label` stands for the application's own lookup of a permission's words by its name.
      if let AuditTerm::Value { field: "permissions", value, .. } = term
          && let Some(label) = permission_label(value)
      {
          return trans(label);
      }
      // ...the keys above, as before.
  #     term.english()
  }
  # }
  # fn permission_label(name: &str) -> Option<&'static str> { (name == "audit.view").then_some("permissions.audit_view") }
  # mod laravel_rust_localization { pub fn trans(key: &str) -> String { key.to_owned() } }
  # #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
  # impl laravel_rust_audit::Auditable for User { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
  # fn main() {}
  ```

- `AuditTerm::Context(name)`, for the names of what an entry notes besides its changes through `with`, under `audit.context.<name>`; by default spelled out, `batch_id` as `Batch id`.

The pages show a point in time stored as a value, such as an expiry, as they show when the entry was written: in the reader's language and time zone.

## 5. What only your application knows

Implement `Auditable` for each model the log watches: the name it shows for a record, and the columns it records.

```rust,no_run
use laravel_rust_audit::{Auditable, Audited};

impl Auditable for User {
    fn audit_label(&self) -> String {
        self.name.clone()
    }

    fn audited() -> Audited<Self> {
        Audited::columns()
            .column(User::name)
            .column(User::email)
            .column(User::is_super_admin)
            .masked(User::password)
    }
}
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# fn main() {}
```

A column with its values must hold a type that serializes; a secret such as the framework's `PasswordHash` doesn't, and goes in with `masked`. The log names a model by its morph name (`#[model(morph = "...")]`, by default the struct's name in snake case) and its key.

Where the pages go, and behind which prefix, is yours to choose:

```rust,no_run
# fn example() { laravel::Application::configure().with_routing(|routing, _| {
routing.web(|route| {
    route.prefix("/admin").group(laravel_rust_audit::routes::<User>);
});
# }); }
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# impl laravel_rust_audit::Auditable for User { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# impl laravel_rust_audit::AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) } }
# fn main() {}
```

Under the prefix you choose come `/audit` (the entries, newest first, 50 to a page) and `/audit/{audit_entry}` (one entry). They sign guests in through the framework's `Authenticate`, and answer `404` to anyone `may_read_audit` refuses. A client that asks for JSON gets JSON, with or without `ui`.

The list narrows down by query: `subject=user:5` (one record), `actor=user:5`, or `guest`, `console`, `schedule` or `system` as `actor` (who acted), `action=updated`, `batch` (the entries of one change of many records, by its id), and `from` and `to` (days, `to` included). What doesn't parse is left out, and shown as such. It pages with a cursor, `next_page_url` and `previous_page_url`, so a page stays as fast on the millionth entry as on the first.

## 6. Switch it on

The log is on once installed. The feature flag `audit` switches it off for the whole installation:

```sh
laravel audit:disable
laravel audit:enable
```

From your own code, `laravel_rust_audit::activate()`, `deactivate()` and `is_active()` do the same. **Off, nothing is recorded**: the pages answer `404`, `menu()` lists nothing, the tools are gone, and no entry is written. The entries written before stay and are there again once it is on. The gap itself is on record: switching off writes `audit.switched` with who did it as the last entry before the gap, switching on as the first after it. Switch it only through these, not with `feature::deactivate`, which would leave the gap unnamed.

`laravel_rust_audit::menu::<User>().await?` lists the log's page for your menu, with its label key, link and flag; show it to whom `may_read_audit` says yes.

## Writing your own entries

What isn't a model write, the application writes itself, with an action it declared:

```rust,no_run
use laravel_rust_audit::{Subject, audit};

# async fn example() -> laravel::Result<()> {
audit(MODULE_SWITCHED)
    .on(Subject::named("module", "crm").labeled("CRM"))
    .changed("active", false, true)
    .with("reason", "trial")
    .await?;
# Ok(()) }
# const MODULE_SWITCHED: laravel_rust_audit::Action = laravel_rust_audit::Action::new("modules.switched");
# fn main() {}
```

`on` also takes a model (`.on(&team)`). `changed` records a field's old and new value, `masked` only that it changed; a field whose name looks like a secret (`password`, `token`, `api_key`, `recovery_codes`, …) is masked by itself. `with` adds context. Inside the values of `changed` and `with`, at any depth, a field whose name looks like a secret keeps `[removed]` instead of its value. Writing an action nobody declared fails.

Which names look like a secret is the list every Laravel for Rust package shares. Name your application's own with `.secret_names(..)` on the provider: parts of names that are secrets here too, and names that only look like one, such as `password_reset` for a yes or no:

```rust,no_run
# use laravel_rust_audit::{AuditServiceProvider, SecretNames};
# fn example() { let _ =
AuditServiceProvider::<User>::new()
    .secret_names(SecretNames::default().also(["iban"]).except(["password_reset"]))
# ; }
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# impl laravel_rust_audit::Auditable for User { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# impl laravel_rust_audit::AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) } }
# fn main() {}
```

A write by query fires no model event, so the log doesn't see it by itself. Run it through the log instead:
`delete_many` and `update_many` take the model's query, lock the rows it matches in the order of their keys, change
exactly those, and write an entry for each record, all in one transaction. Each entry keeps every column the model
names, as for a single record, and the query's condition as SQL with placeholders under `condition`, never the values
bound to it. All entries of one such change share a batch (`batch.id`, and `batch.records`, the number of records it
changed and so of its entries; to a reader who doesn't see some of them, only those they see), which the pages, the
tools and `audit:list --batch` narrow down to. A change that changes no record writes no entry, and however many records
it matches, it takes a few statements for each 500 of them, not one for each. On MySQL and MariaDB two such changes on
the same rows can deadlock; the database then ends one, and it runs again from the start, up to three times in all.

```rust,no_run
# use laravel::prelude::*;
# use laravel::model::update;
use laravel_rust_audit::{delete_many, update_many};

# async fn example() -> laravel::Result<()> {
let deleted = delete_many(User::query().filter(User::is_active.eq(false)))
    .with("reason", "inactive for two years")
    .await?;

let archived = update_many(Post::query().filter(Post::published_at.is_null()), |drafts| {
    update!(drafts { archived: true })
})
.await?;
# let _ = (deleted, archived); Ok(()) }
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# impl laravel_rust_audit::Auditable for User { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# #[laravel::model::model] struct Post { id: i64, published_at: Option<laravel::time::Timestamp>, archived: bool }
# impl laravel_rust_audit::Auditable for Post { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# fn main() {}
```

`update_many` gives its closure a query for up to 500 of the locked records at a time and writes an entry for each
record whose recorded columns changed. A masked column can't be compared: name it with `.masked(User::password)` when
the update sets it. Since the change may run again, the closure is a `Fn`.

For SQL the log runs no part of, read the rows it returns and write them down: `audit_deleted_many(&rows)` for rows
deleted, as one batch in one statement for each 500; `audit_deleted(&user)` and `audit_updated(&before, &after)` for a
single row, with each column whose value differs.

```rust,no_run
# use laravel::db;
use laravel_rust_audit::audit_deleted_many;

# async fn example() -> laravel::Result<()> {
let gone = db::query!("DELETE FROM users WHERE is_active = false RETURNING *")
    .select_as::<User>()
    .await?;
audit_deleted_many(&gone).with("reason", "cleanup").await?;
# Ok(()) }
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# impl laravel_rust_audit::Auditable for User { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# fn main() {}
```

Reading a record the application wants on record, such as an export or a support view of someone's account, is an
entry of the built-in action `read`: it names who read which record, never what it holds.

```rust,no_run
# async fn example(customer: User) -> laravel::Result<()> {
laravel_rust_audit::audit_read(&customer).with("reason", "export").await?;
# Ok(()) }
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# impl laravel_rust_audit::Auditable for User { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# fn main() {}
```

### What other packages change

A package that keeps its own tables, such as roles or API tokens, tells its changes as events: laravel-rust-permissions
in `events` (`RoleCreated`, `RolesChanged`, …), laravel-rust-api-tokens (`TokenIssued`, `TokensRevoked`) and
laravel-rust-mcp-access (`McpSettingsChanged`). Listen to them with `#[listener(at_dispatch)]`, so the entry is written
in the package's transaction and kept or undone with the change, and write it with `audit`; the listener runs where the
change was made, so the entry names who acted, through a token too. The packages don't depend on the log, nor it on them.

```rust,no_run
use laravel::event::{Event, listener};
use laravel_rust_audit::{Action, Subject, audit};
use laravel_rust_permissions::events::RoleUpdated;

#[listener(at_dispatch)]
pub async fn role_updated(event: Event<RoleUpdated>) -> laravel::Result<()> {
    audit(Action::UPDATED)
        .on(Subject::named("role", event.role_id.to_string()).labeled(&event.after.name))
        .changed("name", &event.before.name, &event.after.name)
        .await
}
# mod laravel_rust_permissions { pub mod events {
#     #[derive(Debug, Clone, laravel::event::Event)] pub struct RoleUpdated { pub role_id: i64, pub before: RoleState, pub after: RoleState }
#     #[derive(Debug, Clone)] pub struct RoleState { pub name: String }
# } }
# fn main() {}
```

## Who acted

| Where | `Actor` |
| --- | --- |
| A request of the `web` group | `Account`, the signed-in account, or `Guest` |
| An MCP tool, through `mcp::attributed` | `Token`, the token's holder and the token |
| A request of the `api` group | `Guest`, until the code behind its guard calls `act_as` |
| A scheduled task | `Schedule`, with the task's name |
| A command run by hand | `Console`, with the command where it names itself |
| A queued job | whoever dispatched it |
| The server or a queue worker on its own | `System` |

The framework doesn't tell which command runs, so a command that wants its name on record says it; the log's own `audit:enable` and `audit:disable` do. Code that signs in a caller another way, such as an API token outside MCP, names them the same way. Build the variants with fields through their functions, as they may gain fields:

```rust,no_run
use laravel_rust_audit::{Actor, act_as};

# fn example(user: User, token: laravel_rust_api_tokens::ApiToken) {
act_as(&Actor::console("users:import"));
act_as(&Actor::token("user", user.id, &user.name, token.id, &token.name));
# }
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# fn main() {}
```

Account kinds are model morph names; `guest`, `console`, `schedule` and `system` are taken, so an entry naming an account of such a kind, or of one that isn't 1 to 32 lower-case letters, digits and `_`, fails.

## Privacy

An audit log keeps personal data, so it keeps as little as it can:

- **Only named columns.** A column is recorded only when its model names it; a masked column only as changed.
- **No secrets.** Values under names that look like secrets become `[removed]`, at any depth; a column with such a name must be masked. Long texts are shortened to 1000 characters, names to 255.
- **No control characters.** Control characters and the marks that turn text around become `�`, so a name can't steer the terminal that `audit:list` prints to, nor read as another on the pages. The pages also set every text from an entry apart from the text around it, so even a row written past the log, straight into the table, can't turn a page's words around.
- **The address, if you want it.** An entry keeps the request's ID and address, so a change can be traced to a request in the logs; `without_ip()` keeps only the ID. The ID is the one the framework gives the request, which takes a client's `X-Request-Id`: it ties an entry to logs, it proves nothing about who sent it.
- **Names as they were.** An entry keeps the record's and the actor's name at the time, so it stays readable after they are gone, until the entry is deleted at the end of its time.
- **A limited time.** 365 days unless you choose otherwise; `audit:prune` deletes older entries daily. An entry is deleted as a whole, with its address and names.

Say in your privacy notice what the log keeps, for how long and why.

## Against tampering

The log writes entries and deletes old ones; it never changes one. Give the application's database user `INSERT`, `SELECT` and `DELETE` on `audit_entries`, and no `UPDATE`, so that not even the application can change an entry after the fact. Someone with the database's own rights still can; a log that proves it wasn't touched needs a store outside the database.

## Pages

With the `ui` feature the pages come with the crate. Run `laravel audit:ui` after installing and after every update: it writes them to `resources/js/pages/vendor/audit` and `resources/js/vendor/audit`, replacing what an earlier version wrote, and Vite builds them with your own pages. Check the files in.

The pages read their props from `@/wayfinder/pages`, which `laravel wayfinder:generate` writes from the package's Rust types; their names begin with `Audit`. Register `WayfinderServiceProvider` and run `laravel wayfinder:generate` after `laravel audit:ui`, as for your own pages.

The pages draw their list with your application's table. Hand it to them once, around every page:

```tsx
import { AuditUi } from '@/vendor/audit/ui';

<AuditUi DataTable={DataTable}>{page}</AuditUi>;
```

The table gets the columns, rows, `query` and filters (`select` and `date`) the pages give it; the links to the pages before and after the pages draw themselves, as a cursor knows no page numbers.

The command replaces and removes only files that start with its line `// Generated by laravel-rust-audit …`. A file of your own where a page goes, or a symbolic link on the way, stops it before it writes anything, with a message naming the path. The pages' wording comes in German and English (`vendor/audit/i18n`); any text can be overridden under the same key in the translations your pages share. They show a value in the reader's words: a switch as on or off (`audit.values.on`, `audit.values.off`), a list of texts or numbers separated by commas, an empty one as `audit.values.empty`.

## MCP

With `mcp`, `laravel_rust_audit::mcp::tools(area)` gives the log's tools for one area of your [`laravel-rust-mcp-access`](https://crates.io/crates/laravel-rust-mcp-access) setup: `audit_entries_list` and `audit_entry_show`. Both only read. Put them in an area only the people who may read the log reach, so that nobody else sees them listed.

Hand every tool of your application through `mcp::attributed`, so that what a tool changes is written as its token holder's, with the token, rather than as a guest's:

```rust,no_run
# use laravel_rust_mcp_access::McpAccessServiceProvider;
# fn example(tools: Vec<std::sync::Arc<dyn laravel_rust_mcp_access::Tool<User>>>) { let _ =
McpAccessServiceProvider::new(laravel_rust_audit::mcp::attributed(tools))
# ; }
# #[derive(Clone, Copy, Debug, PartialEq, Eq)] enum Area { Admin }
# impl laravel_rust_mcp_access::McpArea for Area { const ALL: &'static [Self] = &[Area::Admin]; fn ability(self) -> laravel_rust_api_tokens::Ability { laravel_rust_api_tokens::Ability::new("admin", "Administration") } }
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# impl laravel_rust_audit::Auditable for User { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# impl laravel_rust_audit::AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) } }
# impl laravel_rust_api_tokens::HasApiTokens for User { type Key = i64; async fn find_token_holder(_: &str, _: i64) -> laravel::Result<Option<Self>> { Ok(None) } fn token_holder_id(&self) -> i64 { self.id } async fn may_use_tokens(&self) -> laravel::Result<bool> { Ok(true) } async fn may_grant(&self, _: &laravel_rust_api_tokens::Ability) -> laravel::Result<bool> { Ok(true) } }
# impl laravel_rust_mcp_access::McpHolder for User { type Area = Area; fn holder_name(&self) -> String { self.name.clone() } async fn may_use_mcp(&self) -> laravel::Result<bool> { Ok(true) } async fn may_reach(&self, _: Area, _: laravel_rust_mcp_access::Reach<'_>) -> laravel::Result<bool> { Ok(true) } }
# fn main() {}
```

Your token holder names the person behind a token through `AuditHolder`, and what a token keeps from them besides what they don't see anyway. A holder who is no person, such as a service account, finds nothing:

```rust,no_run
# use laravel::prelude::*;
# use laravel_rust_mcp_access::McpArea;
use laravel_rust_api_tokens::ApiToken;
use laravel_rust_audit::mcp::{AuditHolder, Kind};
use laravel_rust_audit::Subject;

impl AuditHolder for User {
    type Viewer = User;

    fn audit_viewer(&self) -> Option<&User> {
        Some(self)
    }

    async fn hidden_through(&self, token: &ApiToken) -> laravel::Result<Vec<Subject>> {
        if token.can(Area::Admin.ability()) {
            return Ok(Vec::new());
        }
        let others = User::query().filter(User::is_super_admin.eq(true) & User::id.ne(self.id)).get().await?;
        Ok(others.iter().map(Subject::of).collect())
    }

    fn hidden_kinds_through(&self, token: &ApiToken) -> Vec<Kind> {
        if token.can(Area::Admin.ability()) {
            return Vec::new();
        }
        vec![Kind::of::<Role>(), Kind::named("module")]
    }
}

# fn example() {
let mut tools = my_tools();
tools.extend(laravel_rust_audit::mcp::tools::<User>(Area::Admin));
# }
# fn my_tools() -> Vec<std::sync::Arc<dyn laravel_rust_mcp_access::Tool<User>>> { Vec::new() }
# #[laravel::model::model] struct Role { id: i64, name: String }
# #[derive(Clone, Copy, Debug, PartialEq, Eq)] enum Area { Admin }
# impl laravel_rust_mcp_access::McpArea for Area { const ALL: &'static [Self] = &[Area::Admin]; fn ability(self) -> laravel_rust_api_tokens::Ability { laravel_rust_api_tokens::Ability::new("admin", "Administration") } }
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# impl laravel_rust_audit::Auditable for User { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# impl laravel_rust_audit::AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) } }
# impl laravel_rust_api_tokens::HasApiTokens for User { type Key = i64; async fn find_token_holder(_: &str, _: i64) -> laravel::Result<Option<Self>> { Ok(None) } fn token_holder_id(&self) -> i64 { self.id } async fn may_use_tokens(&self) -> laravel::Result<bool> { Ok(true) } async fn may_grant(&self, _: &laravel_rust_api_tokens::Ability) -> laravel::Result<bool> { Ok(true) } }
# impl laravel_rust_mcp_access::McpHolder for User { type Area = Area; fn holder_name(&self) -> String { self.name.clone() } async fn may_use_mcp(&self) -> laravel::Result<bool> { Ok(true) } async fn may_reach(&self, _: Area, _: laravel_rust_mcp_access::Reach<'_>) -> laravel::Result<bool> { Ok(true) } }
# fn main() {}
```

Each tool asks `may_read_audit` before it reads its arguments and answers "not found" to anyone who may not read. It leaves out the entries the person doesn't see on the pages (`hidden_in_audit`), which no token can show, and besides those about what `hidden_through` names for the token it is called with: a token held to less than its holder, such as an everyday one without the administration's area, sees less than the person. `hidden_through` has no default, so that every application decides what its tokens see. A token that doesn't reach a whole kind of records, such as the roles of an area it isn't given, names the kind in `hidden_kinds_through` rather than each of its records in `hidden_through`: the tools leave out every entry about a record of that kind and every entry an account of that kind made, at the same cost however many there are. `Kind::of::<Role>()` is a model's kind by its morph name, which the compiler checks; `Kind::named` is for a kind that is no model, as in `Subject::named`; a kind that can't be one, such as `Module`, fails the tool rather than hide nothing. Without it a token keeps no kind back. `audit_entries_list` takes the filters of the page and answers `entries`, `next` (the `cursor` of the following page), `query` and `actions`; `audit_entry_show` takes an `id`. The tools' descriptions are `AuditTerm::Tool` terms, which `AuditHolder::describe` translates, by default through the person's `translate`; override it to describe them to a service account in its language too.

## The routes

| Method | Path | With `ui` | As JSON |
| --- | --- | --- | --- |
| GET | `/audit` | the entries, newest first | the entries with their filters and cursor |
| GET | `/audit/{audit_entry}` | one entry with its changes | the entry |

`routes` mounts both. A client that asks for JSON (`Accept: application/json`) always gets JSON.

## Console

| Command | What it does |
| --- | --- |
| `audit:list` | Lists the newest entries; `--subject`, `--actor`, `--action`, `--batch` and `--limit` (25) narrow it down. |
| `audit:enable`, `audit:disable` | Switches the log on or off for the whole installation: off, nothing is recorded and the pages and tools are gone. |
| `audit:prune` | Deletes entries older than the log keeps, in batches. Scheduled daily by the package. |
| `audit:ui` | Writes the pages into `resources/js` (with `ui`). |

## Without Inertia

Leave the `ui` feature off: the same routes answer JSON for pages of your own (see [The routes](#the-routes)), and `laravel_rust_audit::list` and `find` return the entries as typed values, each asking `may_read_audit` and `hidden_in_audit` first. With `typescript` their types come as TypeScript too.

## Updating

After `cargo update`, run `laravel audit:ui` with `ui`, so the pages in `resources/js` match the new version; `assert_ui_current` fails until you do. A new minor version says under "Upgrading" in CHANGELOG.md what to change.

### From 0.9 to 0.10

Raise this dependency to `0.10`, with `mcp` together with `laravel-rust-mcp-access` 0.10 and every other package of
the application that runs on it. With `mcp`, your `AuditHolder` adds `hidden_through`: what the log's tools leave out
for a token besides `hidden_in_audit`, which they leave out themselves. The deprecated alias of `Subject::labeled` is gone: call `labeled`. CHANGELOG.md lists every step.

### From 0.8 to 0.9

Raise this dependency to `0.9`, with `mcp` together with `laravel-rust-mcp-access` 0.9 and every other package of the
application that runs on it. An application that hides some accounts from the others adds `hidden_in_audit` to its
`AuditViewer`; until then a reader sees the entries about them, as before. A subject is `labeled` now, in US spelling;
the earlier name still works, deprecated. `MenuItem` is made with `MenuItem::new`. CHANGELOG.md lists every step.

### From 0.7 to 0.8

Raise this dependency to `0.8`, with `mcp` together with `laravel-rust-mcp-access` 0.8 and every other package of the
application that runs on it (laravel-rust-authentication 0.14 and laravel-rust-monitor 0.8). Nothing else changes in
the log or its pages; laravel-rust-mcp-access 0.8 says in its own notes what changes for the
endpoint.

### From 0.6 to 0.7

Raise this dependency to `0.7`, with `mcp` together with `laravel-rust-mcp-access` 0.7 and every other package of the
application that runs on it (laravel-rust-authentication 0.13 and laravel-rust-monitor 0.7), and with `ui` run `laravel
audit:ui`. Nothing else changes in the log; laravel-rust-mcp-access 0.7 says in its own notes what changes for the
endpoint.

### From 0.5 to 0.6

With `ui`, the application needs [`laravel-rust-wayfinder`](https://crates.io/crates/laravel-rust-wayfinder) 0.3 with
its `WayfinderServiceProvider`: the pages read their props from `@/wayfinder/pages`. Run `laravel audit:ui`, then
`laravel wayfinder:generate`. With `mcp`, raise `laravel-rust-mcp-access` to 0.6 in the same step.

### From 0.4 to 0.5

Run `laravel migrate`: two migrations add the batch columns to `audit_entries` and their index. The index is built
outside a transaction, so that PostgreSQL keeps taking entries meanwhile; should that build fail, drop the index
`audit_entries_batch_id_id_index` before you migrate again. `AuditFilter` has a field more, `batch`: build one with
`..AuditFilter::default()`. Run `laravel audit:ui` with `ui`. An application that translates the context's names adds
`audit.context.condition` to each language.

### From 0.3 to 0.4

Upgrade the application to laravel-rust 0.3 first, as its `docs/upgrade.md` describes, and raise this dependency to
`0.4` in the same step. The log has a built-in action more, `read`: an application that translates the actions
adds `audit.actions.read` to each language.

## Limitations

- **Writes without model events aren't recorded by themselves.** A bulk `update!` or `delete` on a query, `insert`, `upsert`, a write inside `model::without_events` or with `.quietly()` fires no event, so the log sees nothing. Run changes by query through `delete_many` and `update_many`, and write the others yourself with `audit`, `audit_updated`, `audit_deleted` or `audit_deleted_many`.
- **A model on a connection of its own.** `delete_many` and `update_many` lock and change its rows in a transaction on that connection. The entries go to the log's connection, in a transaction of their own, as the change's last step before it commits: a failed write undoes the change, but the two don't commit as one, and should the change fail to commit after that, its entries stay.
- **Locks, not predicates.** `delete_many` and `update_many` lock the rows a query matches; a row inserted meanwhile that would match isn't changed. The rows stay locked until the whole change is written, and their keys and entries stay in memory until then: for many thousands of records, split the query. Postgres sorts the rows before it locks them, so two changes on the same rows wait for each other. MySQL and MariaDB lock in the order of the index the condition reads, so two of them can deadlock; the one the database ends runs again, up to three times in all, and fails after that. SQLite has no row locks: there a transaction whose rows another connection changed fails when it writes.
- **Only a transaction makes it atomic.** Inside `db::transaction` an entry is kept or rolled back with its change. Outside one the framework stores the change before the entry is written; should writing the entry fail, the change stays without it, and the caller still gets the error. Wrap writes that must be on record in a transaction.
- **Hidden accounts are hidden by their entries, not by their name.** `hidden_in_audit` leaves out the entries about a hidden account and those it made. An entry about something else that names one in its label, its changes or its context stays.
- **Only what happened.** Refused attempts are not written; the framework's and your logs have those.
- **Signing in and acting in one request.** The account is noted when the request starts, so what a request does right after signing someone in counts as a guest's.
- **Other ways in name their caller themselves.** In the `api` group outside MCP, the log knows a token's caller only once the code behind the guard calls `act_as`; until then an entry names a guest. A command names itself the same way.
- **The switch holds `true` or `false`.** The framework counts any other value stored for `audit` in the `features` table as on, and replaces one that isn't JSON with the default, on. Change the switch only through `audit:enable`/`audit:disable` or `activate()`/`deactivate()`, which write who switched; never with `laravel::feature`, which would leave the gap unnamed, nor by hand in the table.

## Developing

```sh
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-features --locked             # needs a database at DATABASE_URL
cargo test --no-default-features --locked      # the core alone
cargo deny check
scripts/rust-like-ci.sh                        # CI's Rust jobs with the Rust CI pins, in Docker, with its own databases
npm ci && npm run types:check && npm run check && npm test   # the pages, against stand-ins for shadcn/ui
```

## License

MIT. See `LICENSE`.
