# The README's examples, compiled

The README shows each example as you would write it. Here each one has what it needs around it to compile, in lines
starting with `#` that rustdoc hides: `cargo test --doc --all-features` compiles them, and `tests/readme.rs` checks
that both READMEs show the same code as these, the German one with its comments translated. The guide's examples, in
`docs/guide.md`, are compiled as part of the crate's documentation.

## Example 1 – Quick start

```rust,no_run
use laravel_rust_audit::AuditServiceProvider;

# fn example() { laravel::Application::configure().with_providers(|providers| {
providers.add(AuditServiceProvider::<User>::new().audit::<User>());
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
# fn main() {}
```

## Example 2 – Quick start: the models

```rust,no_run
use laravel_rust_audit::{Auditable, Audited, AuditViewer};

impl Auditable for User {
    fn audit_label(&self) -> String {
        self.name.clone()
    }

    fn audited() -> Audited<Self> {
        Audited::columns()
            .column(User::name)
            .column(User::email)
            .masked(User::password)
    }
}

impl AuditViewer for User {
    async fn may_read_audit(&self) -> laravel::Result<bool> {
        Ok(self.is_super_admin)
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
