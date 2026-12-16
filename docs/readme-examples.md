# The README's examples, compiled

The README shows each example as you would write it. Here each one, under the README's section it stands in, has what it
needs around it to compile, in lines starting with `#` that rustdoc hides: `cargo test --doc --all-features` compiles
them, and `tests/readme.rs` checks that both READMEs show the same code as these, the German one with its comments
translated.

## Example 1 – the introduction

```rust,no_run
use laravel_rust_audit::AuditServiceProvider;

# fn example() { laravel::Application::configure().with_providers(|providers| {
providers.add(AuditServiceProvider::<User>::new().audit::<User>().audit::<Team>());
# }).with_routing(|routing, _| {
routing.web(|route| route.prefix("/admin").group(laravel_rust_audit::routes::<User>));
# }); }
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# struct User {
#     id: i64,
#     #[auth(username)]
#     name: String,
#     email: String,
#     #[serde(skip)]
#     password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     remember_token: Option<laravel::auth::RememberToken>,
#     is_active: bool,
#     is_super_admin: bool,
# }
# impl laravel_rust_audit::Auditable for User {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# impl laravel_rust_audit::AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) } }
# #[laravel::model::model] struct Team { id: i64, name: String }
# impl laravel_rust_audit::Auditable for Team {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# fn main() {}
```

## Example 2 – Register the provider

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
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# struct User {
#     id: i64,
#     #[auth(username)]
#     name: String,
#     email: String,
#     #[serde(skip)]
#     password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     remember_token: Option<laravel::auth::RememberToken>,
#     is_active: bool,
#     is_super_admin: bool,
# }
# impl laravel_rust_audit::Auditable for User {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# impl laravel_rust_audit::AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) } }
# #[laravel::model::model] struct Team { id: i64, name: String }
# impl laravel_rust_audit::Auditable for Team {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# fn main() {}
```

## Example 3 – Connect users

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
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# struct User {
#     id: i64,
#     #[auth(username)]
#     name: String,
#     email: String,
#     #[serde(skip)]
#     password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     remember_token: Option<laravel::auth::RememberToken>,
#     is_active: bool,
#     is_super_admin: bool,
# }
# impl laravel_rust_audit::Auditable for User {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# fn main() {}
```

## Example 4 – Connect users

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
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# struct User {
#     id: i64,
#     #[auth(username)]
#     name: String,
#     email: String,
#     #[serde(skip)]
#     password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     remember_token: Option<laravel::auth::RememberToken>,
#     is_active: bool,
#     is_super_admin: bool,
# }
# impl laravel_rust_audit::Auditable for User {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# fn main() {}
```

## Example 5 – Connect users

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
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# struct User {
#     id: i64,
#     #[auth(username)]
#     name: String,
#     email: String,
#     #[serde(skip)]
#     password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     remember_token: Option<laravel::auth::RememberToken>,
#     is_active: bool,
#     is_super_admin: bool,
# }
# impl laravel_rust_audit::Auditable for User {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# fn main() {}
```

## Example 6 – What only your application knows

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
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# struct User {
#     id: i64,
#     #[auth(username)]
#     name: String,
#     email: String,
#     #[serde(skip)]
#     password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     remember_token: Option<laravel::auth::RememberToken>,
#     is_active: bool,
#     is_super_admin: bool,
# }
# fn main() {}
```

## Example 7 – What only your application knows

```rust,no_run
# fn example() { laravel::Application::configure().with_routing(|routing, _| {
routing.web(|route| {
    route.prefix("/admin").group(laravel_rust_audit::routes::<User>);
});
# }); }
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# struct User {
#     id: i64,
#     #[auth(username)]
#     name: String,
#     email: String,
#     #[serde(skip)]
#     password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     remember_token: Option<laravel::auth::RememberToken>,
#     is_active: bool,
#     is_super_admin: bool,
# }
# impl laravel_rust_audit::Auditable for User {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# impl laravel_rust_audit::AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) } }
# fn main() {}
```

## Example 8 – Writing your own entries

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

## Example 9 – Writing your own entries

```rust,no_run
# use laravel_rust_audit::{AuditServiceProvider, SecretNames};
# fn example() { let _ =
AuditServiceProvider::<User>::new()
    .secret_names(SecretNames::default().also(["iban"]).except(["password_reset"]))
# ; }
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# struct User {
#     id: i64,
#     #[auth(username)]
#     name: String,
#     email: String,
#     #[serde(skip)]
#     password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     remember_token: Option<laravel::auth::RememberToken>,
#     is_active: bool,
#     is_super_admin: bool,
# }
# impl laravel_rust_audit::Auditable for User {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# impl laravel_rust_audit::AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) } }
# fn main() {}
```

## Example 10 – Writing your own entries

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
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# struct User {
#     id: i64,
#     #[auth(username)]
#     name: String,
#     email: String,
#     #[serde(skip)]
#     password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     remember_token: Option<laravel::auth::RememberToken>,
#     is_active: bool,
#     is_super_admin: bool,
# }
# impl laravel_rust_audit::Auditable for User {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# #[laravel::model::model] struct Post { id: i64, published_at: Option<laravel::time::Timestamp>, archived: bool }
# impl laravel_rust_audit::Auditable for Post {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# fn main() {}
```

## Example 11 – Writing your own entries

```rust,no_run
# use laravel::db;
use laravel_rust_audit::audit_deleted_many;

# async fn example() -> laravel::Result<()> {
let gone = db::query!("DELETE FROM users WHERE is_active = false RETURNING *")
    .select_as::<User>()
    .await?;
audit_deleted_many(&gone).with("reason", "cleanup").await?;
# Ok(()) }
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# struct User {
#     id: i64,
#     #[auth(username)]
#     name: String,
#     email: String,
#     #[serde(skip)]
#     password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     remember_token: Option<laravel::auth::RememberToken>,
#     is_active: bool,
#     is_super_admin: bool,
# }
# impl laravel_rust_audit::Auditable for User {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# fn main() {}
```

## Example 12 – Writing your own entries

```rust,no_run
# async fn example(customer: User) -> laravel::Result<()> {
laravel_rust_audit::audit_read(&customer).with("reason", "export").await?;
# Ok(()) }
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# struct User {
#     id: i64,
#     #[auth(username)]
#     name: String,
#     email: String,
#     #[serde(skip)]
#     password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     remember_token: Option<laravel::auth::RememberToken>,
#     is_active: bool,
#     is_super_admin: bool,
# }
# impl laravel_rust_audit::Auditable for User {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# fn main() {}
```

## Example 13 – What other packages change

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
#     #[derive(Debug, Clone, laravel::event::Event)]
#     pub struct RoleUpdated {
#         pub role_id: i64,
#         pub before: RoleState,
#         pub after: RoleState,
#     }
#     #[derive(Debug, Clone)] pub struct RoleState { pub name: String }
# } }
# fn main() {}
```

## Example 14 – Who acted

```rust,no_run
use laravel_rust_audit::{Actor, act_as};

# fn example(user: User, token: laravel_rust_api_tokens::ApiToken) {
act_as(&Actor::console("users:import"));
act_as(&Actor::token("user", user.id, &user.name, token.id, &token.name));
# }
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# struct User {
#     id: i64,
#     #[auth(username)]
#     name: String,
#     email: String,
#     #[serde(skip)]
#     password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     remember_token: Option<laravel::auth::RememberToken>,
#     is_active: bool,
#     is_super_admin: bool,
# }
# fn main() {}
```

## Example 15 – MCP

```rust,no_run
# use laravel_rust_mcp_access::McpAccessServiceProvider;
# fn example(tools: Vec<std::sync::Arc<dyn laravel_rust_mcp_access::Tool<User>>>) { let _ =
McpAccessServiceProvider::new(laravel_rust_audit::mcp::attributed(tools))
# ; }
# #[derive(Clone, Copy, Debug, PartialEq, Eq)] enum Area { Admin }
# impl laravel_rust_mcp_access::McpArea for Area {
#     const ALL: &'static [Self] = &[Area::Admin];
#     fn ability(self) -> laravel_rust_api_tokens::Ability {
#         laravel_rust_api_tokens::Ability::new("admin", "Administration")
#     }
# }
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# struct User {
#     id: i64,
#     #[auth(username)]
#     name: String,
#     email: String,
#     #[serde(skip)]
#     password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     remember_token: Option<laravel::auth::RememberToken>,
#     is_active: bool,
#     is_super_admin: bool,
# }
# impl laravel_rust_audit::Auditable for User {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# impl laravel_rust_audit::AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) } }
# impl laravel_rust_api_tokens::HasApiTokens for User {
#     type Key = i64;
#     async fn find_token_holder(_: &str, _: i64) -> laravel::Result<Option<Self>> {
#         Ok(None)
#     }
#     fn token_holder_id(&self) -> i64 {
#         self.id
#     }
#     async fn may_use_tokens(&self) -> laravel::Result<bool> {
#         Ok(true)
#     }
#     async fn may_grant(&self, _: &laravel_rust_api_tokens::Ability) -> laravel::Result<bool> {
#         Ok(true)
#     }
# }
# impl laravel_rust_mcp_access::McpHolder for User {
#     type Area = Area;
#     fn holder_name(&self) -> String {
#         self.name.clone()
#     }
#     async fn may_use_mcp(&self) -> laravel::Result<bool> {
#         Ok(true)
#     }
#     async fn may_reach(&self, _: Area, _: laravel_rust_mcp_access::Reach<'_>) -> laravel::Result<bool> {
#         Ok(true)
#     }
# }
# fn main() {}
```

## Example 16 – MCP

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
# impl laravel_rust_mcp_access::McpArea for Area {
#     const ALL: &'static [Self] = &[Area::Admin];
#     fn ability(self) -> laravel_rust_api_tokens::Ability {
#         laravel_rust_api_tokens::Ability::new("admin", "Administration")
#     }
# }
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# struct User {
#     id: i64,
#     #[auth(username)]
#     name: String,
#     email: String,
#     #[serde(skip)]
#     password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     remember_token: Option<laravel::auth::RememberToken>,
#     is_active: bool,
#     is_super_admin: bool,
# }
# impl laravel_rust_audit::Auditable for User {
#     fn audit_label(&self) -> String {
#         String::new()
#     }
#     fn audited() -> laravel_rust_audit::Audited<Self> {
#         laravel_rust_audit::Audited::columns()
#     }
# }
# impl laravel_rust_audit::AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) } }
# impl laravel_rust_api_tokens::HasApiTokens for User {
#     type Key = i64;
#     async fn find_token_holder(_: &str, _: i64) -> laravel::Result<Option<Self>> {
#         Ok(None)
#     }
#     fn token_holder_id(&self) -> i64 {
#         self.id
#     }
#     async fn may_use_tokens(&self) -> laravel::Result<bool> {
#         Ok(true)
#     }
#     async fn may_grant(&self, _: &laravel_rust_api_tokens::Ability) -> laravel::Result<bool> {
#         Ok(true)
#     }
# }
# impl laravel_rust_mcp_access::McpHolder for User {
#     type Area = Area;
#     fn holder_name(&self) -> String {
#         self.name.clone()
#     }
#     async fn may_use_mcp(&self) -> laravel::Result<bool> {
#         Ok(true)
#     }
#     async fn may_reach(&self, _: Area, _: laravel_rust_mcp_access::Reach<'_>) -> laravel::Result<bool> {
#         Ok(true)
#     }
# }
# fn main() {}
```
