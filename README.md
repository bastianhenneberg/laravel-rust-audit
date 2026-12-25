# Laravel Rust Audit

An audit log for [Laravel for Rust](https://github.com/laravel/rust-framework) applications: who changed what on which
record, and when, with the old and new value of each column, kept in the application's own database.

This is a community package. It is not made, maintained or endorsed by Laravel.

[![crates.io](https://img.shields.io/crates/v/laravel-rust-audit.svg)](https://crates.io/crates/laravel-rust-audit)
[![docs.rs](https://img.shields.io/docsrs/laravel-rust-audit)](https://docs.rs/laravel-rust-audit)
[![CI](https://github.com/bastianhenneberg/laravel-rust-audit/actions/workflows/ci.yml/badge.svg)](https://github.com/bastianhenneberg/laravel-rust-audit/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/crates/l/laravel-rust-audit.svg)](LICENSE)

[Deutsch](README.de.md)

![An entry of the audit log: who changed a role's permissions, from where, before and after](https://raw.githubusercontent.com/bastianhenneberg/laravel-rust-audit/main/docs/images/audit-entry.png)

- **Every watched write, with its transaction.** Creating, updating and deleting a model you name writes an entry;
  inside `db::transaction` a change and its entry are kept or rolled back together. So make every such change in one;
  `require_transaction` turns one that isn't into an error while you develop and test.
- **Only the columns you name**, by the model's typed columns. A password goes in masked: the log keeps that it
  changed, never what it holds.
- **Who, not just what.** An entry names the signed-in account, a token or an agent and its holder, a guest, the
  console or a scheduled task, with the request's ID and address.
- **Your own actions too**, such as switching a module on, declared once and checked when the application boots.
- **Kept for a limited time**: 365 days unless you choose otherwise, deleted daily in batches.
- **Your users, your rules.** Your user type says who may read the log; anyone else gets `404`.
- **Pages, JSON, console and MCP**, all on the same functions: Inertia pages with the `ui` feature, and the log's
  tools for [`laravel-rust-mcp-access`](https://crates.io/crates/laravel-rust-mcp-access) with `mcp`.

## Quick start

Laravel for Rust 0.5 · Rust 1.99. You need a database driver and the framework's `features` table
(`laravel::feature::table!()`), which a new application doesn't have, and a user model with an `i64` id (a new
application's is `u64`); for the pages (`ui`), Inertia with React, `laravel-rust-wayfinder` 0.5 with its provider, the
shadcn/ui components `laravel audit:ui` names, and a `DataTable` component of your own, handed to the pages with
`<AuditUi DataTable={…}>`.

```sh
cargo add laravel-rust-audit --features ui
```

Watch a model, and mount the pages under a prefix of your choice:

```rust
use laravel_rust_audit::AuditServiceProvider;

providers.add(AuditServiceProvider::<User>::new().audit::<User>());
routing.web(|route| route.prefix("/admin").group(laravel_rust_audit::routes::<User>));
```

Name the columns it records, and who may read the log:

```rust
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
```

```sh
laravel audit:ui             # writes the pages into resources/js
laravel wayfinder:generate   # writes the pages' prop types
laravel migrate
```

The [guide on docs.rs](https://docs.rs/laravel-rust-audit) sets everything up step by step: actions, changes of many
records, other packages' events, privacy, the pages and the MCP tools, and says what the log doesn't see.
[UPGRADING.md](UPGRADING.md) has the steps from each earlier version.

## Other audit logs

[`laravel-rust-auto-audit`](https://crates.io/crates/laravel-rust-auto-audit) also writes a row for each created,
updated or deleted model in the same transaction as the change; its version 0.3 is for laravel-rust 0.3. This package
records only the columns you name, insists that a column named like a secret is masked and removes such fields from the
context by itself, lets your application say who reads the log, and also records actions and the events of other
packages, with pages and MCP tools to read it.

## Status

Early and moving with Laravel for Rust (0.x). A minor version can break your code; every break is listed in the
[CHANGELOG](CHANGELOG.md) with the steps to upgrade. Security fixes go to the latest minor version: report a
vulnerability privately as described in [SECURITY.md](SECURITY.md).

## License

MIT, see [LICENSE](LICENSE).
