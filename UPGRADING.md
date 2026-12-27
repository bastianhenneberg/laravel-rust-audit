# Upgrading

Each step raises this package by one minor version; going further, take them one after another. The
[CHANGELOG](CHANGELOG.md) lists every change.

## From 0.15 to 0.16

Upgrade the application to laravel-rust 0.7 first, as its `docs/upgrade.md` describes for 0.6 and 0.7, and raise this
dependency to `0.16` in the same step, with `mcp` together with `laravel-rust-mcp-access` 0.16 and
`laravel-rust-api-tokens` 0.11. With `ui`, raise `laravel-rust-wayfinder` to `0.6` too, run `laravel audit:ui`, then
`laravel wayfinder:generate`. There is no migration.

The new plurals and singulars of laravel-rust 0.6 change nothing here: the table stays `audit_entries`, and no route
parameter gets another name. Entries name a record by its model's morph name, such as `user`, not
by its table, so what is in the log stays with its records.

An application that collects the menu entries of several of this author's packages in one list raises them in the same
step: `MenuItem` is one type only where they use the same `laravel-rust-support`, here 0.3.

## From 0.14 to 0.15

Raise this dependency to `0.15`, with `mcp` together with `laravel-rust-mcp-access` 0.15 and `laravel-rust-api-tokens`
0.10. There is no migration. With `ui`, run `laravel audit:ui`, then `laravel wayfinder:generate`. The label of each
area's ability is made with `text!`, which `laravel-rust-api-tokens` re-exports:

```rust,ignore
// Before
Area::Audit => Ability::new("audit", "Audit log"),

// After
Area::Audit => Ability::new("audit", text!("Audit log")),
```

## From 0.13 to 0.14

Raise this dependency to `0.14`, with `mcp` together with `laravel-rust-mcp-access` 0.14 and every other package of the
application that runs on it. Run `laravel migrate`: a migration adds the agent's columns to `audit_entries`. With `ui`,
run `laravel audit:ui`, then `laravel wayfinder:generate`.

1. With `mcp`, change `token: &ApiToken` to `called_by: CalledBy<'_>` in your `hidden_through` and
   `hidden_kinds_through`, with `use laravel_rust_audit::mcp::CalledBy`, and `match` on it: `CalledBy::Token(token)` is
   the token as before, and for `CalledBy::Agent(agent)` you decide what an agent sees. It holds no abilities, so let it
   see no more than a token without them.
2. Agents that call through an entrance of laravel-rust-mcp-access may not read the log, and are told so. Answer
   `agent_may_read_audit` in your `AuditHolder` to let them.
3. Hand the tools of an entrance through `mcp::attributed` too, or their changes are written as a guest's.
4. A `match` on `Actor` already has an arm for later variants; give `Actor::Agent` one of its own where you show who
   acted. In TypeScript, `AuditActor` has the variant `agent`.
5. Translate `audit.actor.agent` and `audit.actor.agent_in` where your application words the pages itself.

## From 0.12 to 0.13

Raise this dependency to `0.13`, with `mcp` together with `laravel-rust-mcp-access` 0.13 and `laravel-rust-api-tokens`
0.9. An application that collects the menu entries of several of this author's packages in one list raises them in the
same step: `MenuItem` is one type only where they use the same `laravel-rust-support`, here 0.2.

The API you use stays the same. The log says its own actions and tools in the
request's language, with their German in the package; a `translate` of your own keeps working, and takes the package's
German when it ends with `term.translated()` instead of `term.english()`. While `APP_DEBUG` is on, a watched model
changed outside a transaction logs a warning: put the change into `db::transaction`. `require_transaction(true)` makes
it an error. With `ui`, run `laravel audit:ui` and `laravel wayfinder:generate`, as after every update.

## From 0.11 to 0.12

Upgrade the application to laravel-rust 0.5 first, as its `docs/upgrade.md` describes, and raise this dependency
to `0.12`, with `ui` `laravel-rust-wayfinder` to 0.5 and with `mcp` `laravel-rust-mcp-access` to 0.12 and
`laravel-rust-api-tokens` to 0.8 in the same step. The package's API is the same. An entry written outside a
transaction costs two statements more, its own begin and commit: a budget of queries that counts one grows by two.
Should the connection drop while such an entry is written, the call returns the error, with the entry there once or
not at all. With `ui`, run `laravel audit:ui`, as after every update.

## From 0.10 to 0.11

Upgrade the application to laravel-rust 0.4 first, as its `docs/upgrade.md` describes, and raise this dependency
to `0.11`, with `ui` `laravel-rust-wayfinder` to 0.4 and with `mcp` `laravel-rust-mcp-access` to 0.11 and
`laravel-rust-api-tokens` to 0.7 in the same step. The package's API is the same.

## From 0.9 to 0.10

Raise this dependency to `0.10`, with `mcp` together with `laravel-rust-mcp-access` 0.10 and every other package of
the application that runs on it. With `mcp`, your `AuditHolder` adds `hidden_through`: what the log's tools leave out
for a token besides `hidden_in_audit`, which they leave out themselves. The deprecated alias of `Subject::labeled` is
gone: call `labeled`. CHANGELOG.md lists every step.

## From 0.8 to 0.9

Raise this dependency to `0.9`, with `mcp` together with `laravel-rust-mcp-access` 0.9 and every other package of the
application that runs on it. An application that hides some accounts from the others adds `hidden_in_audit` to its
`AuditViewer`; until then a reader sees the entries about them, as before. A subject is `labeled` now, in US spelling;
the earlier name still works, deprecated. `MenuItem` is made with `MenuItem::new`. CHANGELOG.md lists every step.

## From 0.7 to 0.8

Raise this dependency to `0.8`, with `mcp` together with `laravel-rust-mcp-access` 0.8 and every other package of the
application that runs on it (laravel-rust-authentication 0.14 and laravel-rust-monitor 0.8). Nothing else changes in
the log or its pages; laravel-rust-mcp-access 0.8 says in its own notes what changes for the
endpoint.

## From 0.6 to 0.7

Raise this dependency to `0.7`, with `mcp` together with `laravel-rust-mcp-access` 0.7 and every other package of the
application that runs on it (laravel-rust-authentication 0.13 and laravel-rust-monitor 0.7), and with `ui` run `laravel
audit:ui`. Nothing else changes in the log; laravel-rust-mcp-access 0.7 says in its own notes what changes for the
endpoint.

## From 0.5 to 0.6

With `ui`, the application needs [`laravel-rust-wayfinder`](https://crates.io/crates/laravel-rust-wayfinder) 0.3 with
its `WayfinderServiceProvider`: the pages read their props from `@/wayfinder/pages`. Run `laravel audit:ui`, then
`laravel wayfinder:generate`. With `mcp`, raise `laravel-rust-mcp-access` to 0.6 in the same step.

## From 0.4 to 0.5

Run `laravel migrate`: two migrations add the batch columns to `audit_entries` and their index. The index is built
outside a transaction, so that PostgreSQL keeps taking entries meanwhile; should that build fail, drop the index
`audit_entries_batch_id_id_index` before you migrate again. `AuditFilter` has a field more, `batch`: build one with
`..AuditFilter::default()`. Run `laravel audit:ui` with `ui`. An application that translates the context's names adds
`audit.context.condition` to each language.

## From 0.3 to 0.4

Upgrade the application to laravel-rust 0.3 first, as its `docs/upgrade.md` describes, and raise this dependency to
`0.4` in the same step. The log has a built-in action more, `read`: an application that translates the actions
adds `audit.actions.read` to each language.
