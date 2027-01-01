# Changelog

All notable changes to this crate are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows [Semantic Versioning](https://semver.org).

## 0.16.3 – 2027-01-02

### Upgrading

Raise the version and run `laravel audit:ui`; nothing in your code changes, and there is no migration.

### Added

- `by` names who did it in one entry, instead of whoever acts there: `audit(ACTION).on(subject).by(&Actor::System)` for
  what the application does by itself while someone is signed in. `act_as` changes every entry that follows, too.

### Fixed

- On a phone the log shows date and time in two lines. Before, a long name beside them broke them into up to four.
- A long name of an account without spaces breaks in its column, too, and no longer widens the table on a larger screen.

## 0.16.2 – 2026-12-29

### Upgrading

Raise the version and run `laravel audit:ui`; nothing in your code changes, and there is no migration.

### Fixed

- The log fits a phone's screen when a record or an account has a long name without spaces, such as an email address:
  the name breaks. Before, it pushed the table past the edge, and what stood there was reached by scrolling sideways.

## 0.16.1 – 2026-12-28

### Documentation

- The guide says what `laravel feature:purge` does to the log's switch: without names, or with `audit`, it switches the
  log on again and no entry says so.

## 0.16.0 – 2026-12-27

The package runs on laravel-rust 0.7, with `mcp` on laravel-rust-mcp-access 0.16.

### Upgrading

See [UPGRADING.md](UPGRADING.md): upgrade the application to laravel-rust 0.7 in the same step. Nothing in your code
changes for this package, there is no migration, and no table or route parameter gets another name.

### Changed

- **Breaking:** the package needs `laravel-rust` 0.7, with `ui` `laravel-rust-wayfinder` 0.6 and with `mcp`
  `laravel-rust-mcp-access` 0.16, and its `MenuItem` is that of `laravel-rust-support` 0.3.

## 0.15.1 – 2026-12-26

### Fixed

- With `mcp`, the log's tools refuse a field they don't take under its own name instead of passing over it, so a
  misspelled filter no longer answers with the whole log as if it were filtered. It needs laravel-rust-mcp-access
  0.15.2, which the dependency now names, and each tool's schema says `additionalProperties: false`.

## 0.15.0 – 2026-12-26

With `mcp`, the log's tools run on laravel-rust-mcp-access 0.15, whose areas have a label made with `text!("…")`.

### Upgrading

See [UPGRADING.md](UPGRADING.md): with `mcp`, raise `laravel-rust-mcp-access` to 0.15 and `laravel-rust-api-tokens`
to 0.10 with it, and wrap the labels of the areas' abilities in `text!`. Without `mcp` nothing changes.

### Changed

- **Breaking:** with `mcp`, `AuditHolder` and `mcp::tools` build on `laravel-rust-mcp-access` 0.15.

## 0.14.0 – 2026-12-25

The log names an agent that calls without a token, through an entrance of the application's own in
laravel-rust-mcp-access 0.14, and lets it read only where the application says so.

### Upgrading

See [UPGRADING.md](UPGRADING.md): `AuditHolder::hidden_through` and `hidden_kinds_through` take a `CalledBy`, and a
migration adds the agent's columns to the log.

### Added

- `Actor::Agent` and `Actor::agent`: an entry names the account an agent acts as, whom it acts for and its session, in
  the new columns `agent_principal` and `agent_session` of `audit_entries`. `mcp::attributed` names an agent by itself,
  the pages say "Agent for …" (`audit.actor.agent`, `audit.actor.agent_in`), and `audit:list` shows it. The filter
  `actor=user:5` finds what agents did as the account, as it does for its tokens.
- `mcp::CalledBy`, handed on from `laravel-rust-mcp-access`: the token or the agent that called.
- `AuditHolder::agent_may_read_audit`: whether an agent may read the log. No unless the application says so; the tools
  then answer "Agents may not read the audit log here." rather than "not found".

### Changed

- **Breaking:** with `mcp`, `AuditHolder::hidden_through` and `hidden_kinds_through` take `CalledBy<'_>` instead of
  `&ApiToken`, and the package runs on `laravel-rust-mcp-access` 0.14.
- The type `AuditActor` of the pages has a variant `agent`.
- With `mcp`, the package no longer depends on `laravel-rust-api-tokens` itself.

## 0.13.0 – 2026-12-24

Switching the log and its entry are one change, a watched model changed outside a transaction can be refused, and the
log's own words are translated by the framework, with their German in the package.

### Upgrading

- Raise this dependency to `0.13`, with `mcp` together with `laravel-rust-mcp-access` 0.13 and
  `laravel-rust-api-tokens` 0.9. An application that collects the menu entries of several of this author's packages
  in one list raises them in the same step: `MenuItem` is one type only where they use the same `laravel-rust-support`,
  here 0.2.
- `AuditViewer::translate` and `AuditHolder::describe` now translate with the framework's `lang::get!` unless you write
  your own: with `APP_LOCALE=de`, or `lang::set_locale("de")` for the request, the log says its own actions and tools in
  German. A `translate` of your own keeps working. To use the package's German in it, end it with `term.translated()`
  instead of `term.english()`.
- While `APP_DEBUG` is on, a watched model changed outside a transaction now logs a warning. Put the change into
  `db::transaction`, so that it isn't kept when its entry fails.
- With `ui`, run `laravel audit:ui` and `laravel wayfinder:generate`, as after every update. There is no new migration.

### Added

- `AuditServiceProvider::require_transaction(true)`: a watched model changed outside a transaction ends in an error that
  names the model, for development and tests. The framework stores a change before the entry is written, so outside a
  transaction a failure between the two keeps the change without its entry. Off unless set.
- `AuditTerm::translated`: a term in the current language. `lang/de.json` in the package has the German.

### Fixed

- Switching the log on or off and the entry about it are one transaction, decided on the switch as read under its lock.
  Two who switched at once each wrote an entry, and a switch whose entry failed stayed switched without one. Where
  the application keeps its features outside the database, there is no row to lock: the entry is written first, then the
  switch.
- The pages take the wording an application gives them from laravel-rust-localization 0.9 too, which shares every text
  by its whole key. They looked for the groups of earlier versions only, and showed their own.

### Changed

- `MenuItem` and `SecretNames` are from `laravel-rust-support` 0.2, as in this author's other packages from now on.

## 0.12.0 – 2026-12-23

The package runs on `laravel-rust` 0.5, with `laravel-rust-wayfinder` 0.5, `laravel-rust-mcp-access` 0.12 and
`laravel-rust-api-tokens` 0.8 for the features that use them, and a lost connection writes an entry once at most.

### Upgrading

This release requires laravel-rust 0.5. Upgrade the application to laravel-rust 0.5 first, as its `docs/upgrade.md`
describes, and raise this dependency to `0.12` in the same step, with `laravel-rust-mcp-access` 0.12 and
`laravel-rust-api-tokens` 0.8 if the application uses `mcp`: an application on laravel-rust 0.5 can't use a package
built for 0.4. With `ui`, raise `laravel-rust-wayfinder` to 0.5 as well and run `laravel audit:ui`.

An entry written outside a transaction, of a watched model saved there or with `audit`, `audit_updated`,
`audit_deleted` or `audit_deleted_many`, now costs two statements more: the begin and the commit of its own
transaction. In a transaction of the application's it costs nothing more. Should the connection drop while such an
entry is written, the call returns the error, and the entry is there once or not at all; before, the framework's new
retry could have written it twice while the call succeeded. A budget of queries that counts such a write grows by two.

### Fixed

- A lost connection writes an entry once at most. laravel-rust 0.5 runs a statement once more on a new connection when
  the old one drops, so an entry the database had stored before its reply was lost was in the log twice. An entry
  outside a transaction gets one of its own now, which the framework doesn't run again; inside the transaction of a
  change it joins that one as before.

### Changed

- `audit:prune` deletes in the command itself again instead of in a task it started for that. laravel-rust 0.5 keeps
  large futures off the stack in debug builds, so a scheduled run no longer overflows it.

## 0.11.3 – 2026-12-18

### Documentation

- The README is short: what the package does, a quick start, its status and a screenshot, with a note at the top that
  this is a community package, not made by Laravel. The reference moved to the guide on docs.rs (`docs/guide.md`, the
  crate documentation), whose examples compile as doctests; the steps for an update are in [UPGRADING.md](UPGRADING.md).
- The crate metadata links the documentation and says it is a community package.
- The quick start first names what the package needs, with Laravel for Rust 0.4 and Rust 1.99, and its steps run in
  the order shown.

### Security

- Requires `laravel-rust-mcp-access` 0.11.2 or newer, with its fixes that keep secrets out of the MCP log. This
  package's own lock file doesn't change an application's: an application whose `Cargo.lock` holds an older version runs
  `cargo update -p laravel-rust-mcp-access`.
- Requires `laravel-rust-api-tokens` 0.7.2 or newer, with its fix that keeps a presented token's secret out of debug
  output. This package's own lock file doesn't change an application's: an application whose `Cargo.lock` holds an older
  version runs `cargo update -p laravel-rust-api-tokens`.

## 0.11.2 – 2026-12-17

### Changed

- The description of the `audit_entries_list` tool takes its page size from `PER_PAGE`, so the two can't drift apart.

### Documentation

- `list` and `find` say that they know the account, not a token: a route or tool of the application's own that
  answers to a token which may see less than its holder hides what the token keeps back itself.

## 0.11.1 – 2026-12-17

### Fixed

- `audit:prune` gets through when the scheduler runs it in a debug build of laravel-rust 0.4. The scheduler's own frames
  take most of the 2 MiB of a worker or test thread there, and with the pruning on top of them an application with more
  scheduled work could overflow it. The pruning now runs in a task of its own, which starts at the foot of the stack,
  with the command's context and tracing span, and the command waits for it. Release builds and the main thread were not
  affected.

## 0.11.0 – 2026-12-17

Built on laravel-rust 0.4, which closes several request and WebSocket memory amplification paths.

### Upgrading

Requires laravel-rust 0.4. Raise `laravel-rust` to `0.4`, with `ui` `laravel-rust-wayfinder` to `0.4`, and with `mcp`
`laravel-rust-mcp-access` to `0.11` and `laravel-rust-api-tokens` to `0.7` in the same step, and follow the
"Upgrading" parts of their changelogs. Nothing in the package's API changes.

### Documentation

- Every example in the API documentation compiles: the doctests build them against a user model and its MCP holder in
  `docs/doctests`, in lines rustdoc hides, instead of skipping them.

- The README shows only the code of its examples, without the lines starting with `#` that only the doctests need:
  `docs/readme-examples.md` has each example with what it needs around it, the doctests compile it, and
  `tests/readme.rs` keeps both READMEs showing the same code. The crate ships that file instead of `README.de.md`,
  so its doctests compile from the published crate too.

## 0.10.1 – 2026-12-16

A token can keep whole kinds of records from its holder in the log's MCP tools, at the same cost however many records
there are, and a change of many records counts only the records its reader sees.

### Upgrading

1. With `mcp`, name the kinds of each area a token doesn't reach in `hidden_kinds_through`, and drop their records
   from `hidden_through`. An application that names every note there for a token without the notes' area names
   `Kind::of::<Note>()` instead: naming each record makes the tools slower with every record and fails once they
   outnumber the database's bound parameters. Take a model's kind from `Kind::of::<Model>()`, which the compiler checks,
   not from a string; `Kind::named` is for a kind that is no model, such as `module`.
2. With `ui`, run `laravel wayfinder:generate`: the comment on `AuditBatch.records` changed.

### Added

- `AuditHolder::hidden_kinds_through` and `mcp::Kind` (`Kind::of`, `Kind::named`, `as_str`): the tools leave out every
  entry about a record of a kind a token doesn't see, and every entry an account of that kind made, with one condition
  on the kind instead of one for each record. None by default. A kind that can't be one, such as `Module`, fails the
  tool rather than hide nothing.

### Fixed

- `batch.records` counts only the records whose entries the reader sees, on the pages, in the JSON answers and in the
  tools: before, a reader who didn't see one of a change's records could tell from the count that it was there. The
  count costs a query only on a page with such a change when something is hidden.

## 0.10.0 – 2026-12-15

The log's MCP tools leave out what a token keeps from its holder, the feature `mcp` runs on laravel-rust-mcp-access
0.10, `Subject::labelled` is gone, and the examples in the READMEs compile.

### Upgrading

1. Raise this dependency to `0.10`, and with `mcp` laravel-rust-mcp-access to `0.10` in the same step, together with
   every other package of the application that runs on it, in its version for laravel-rust-mcp-access 0.10: with two
   versions of laravel-rust-mcp-access the application doesn't compile.
2. With `mcp`, add `hidden_through(&self, token: &ApiToken)` to your `AuditHolder`: what a client with that token
   doesn't see besides what `hidden_in_audit` hides from the person, which the tools still leave out themselves.
   `Ok(Vec::new())` keeps nothing more back; name what a token held to less than its holder shouldn't show.
   `ApiToken` is laravel-rust-api-tokens'.
3. Call `Subject::labeled` where you still call `labelled`, deprecated since 0.9.0.
4. With `ui`, run `laravel audit:ui`: the list's page changed.

### Changed

- **Breaking:** `AuditHolder::hidden_through` is required, without a default, as laravel-rust-mcp-access's
  `may_reach` is: every application decides what its tokens see. The tools leave out what it names together with
  `hidden_in_audit`, so that no token shows more than the person sees on the pages.
- **Breaking:** the feature `mcp` runs on laravel-rust-mcp-access 0.10 and brings laravel-rust-api-tokens 0.6.
- The list breaks the names of a record and an actor between words only; before, the table could squeeze them down to
  a letter's width while the changes took the room.

### Removed

- **Breaking:** `Subject::labelled`, deprecated since 0.9.0; `labeled` is the name.

### Documentation

- The examples in both READMEs compile as doctests (with `mcp`) instead of being ignored.

## 0.9.2 – 2026-12-13

### Upgrading

1. With `ui`, run `laravel audit:ui`: the fix is in the page files the command writes into the application.

### Fixed

- The pages look up their texts only in the languages the package has: a locale named like a property of every
  object, such as `constructor`, falls back to English instead of breaking the page.

## 0.9.1 – 2026-12-13

### Documentation

- The README says under "Limitations" what `hidden_in_audit` doesn't hide: an entry about something else that names a
  hidden account, and the count of a batch's records. Its notes for 0.9 name `hidden_in_audit`.

### Tests

- The MCP tools leave out the entries about a hidden account, as the pages do.

## 0.9.0 – 2026-12-13

An application can hide the entries about accounts it hides from a reader, a subject is `labeled` in US spelling, and
the feature `mcp` runs on laravel-rust-mcp-access 0.9.

### Upgrading

1. Raise this dependency to `0.9`, and with `mcp` laravel-rust-mcp-access to `0.9` in the same step, together with every
   other package of the application that runs on it, in its version for laravel-rust-mcp-access 0.9 (laravel-rust-monitor
   0.9, laravel-rust-authentication 0.15): with two versions of laravel-rust-mcp-access the application doesn't
   compile.
2. `MenuItem` is laravel-rust-support's, re-exported here: it has the same fields, but is made with `MenuItem::new`.
3. `Subject::labelled` is `labeled`; the old name still works, deprecated, and goes in the next breaking release.
4. An application that hides some accounts from the others, such as its super admins, adds `hidden_in_audit` to its
   `AuditViewer`, as the guide shows: until then a reader sees the entries about them, as before.
5. With `ui`, run `laravel audit:ui`, then `laravel wayfinder:generate`.

### Added

- `AuditViewer::hidden_in_audit`: the accounts a reader doesn't see. An entry about one of them, or by one of them, is
  left out of the list, the entry's page and the tools, as if it weren't there. Without it nothing is hidden.

### Changed

- Requires laravel-rust-mcp-access 0.9 with `mcp`, and laravel-rust-support 0.1.2.
- `Subject::labeled` replaces `labelled`, which stays as a deprecated alias.
- `MenuItem` is laravel-rust-support's, with the same fields but `#[non_exhaustive]`.
- A choice of the application that can't work, or an action nobody declared, fails as an error of the application
  rather than as an HTTP answer, as in the other packages; it is still a `500` to a request.
- The pages find the language of a locale such as `pt_BR`, and a placeholder such as `:token` no longer replaces the
  start of `:tokens`.

### Documentation

- The README follows the line of the packages: the steps "4. Connect users" and "5. What only your application
  knows", and the sections "The routes" and "Without Inertia". It says that a reader's id is an `i64`, names
  `audit:list --batch`, and points to the Upgrading notes here.
- docs.rs names the items of each feature; the README is compiled as a doctest. CI checks American spelling.

### Semver

A minor release: the tools take laravel-rust-mcp-access's `McpHolder` and `Tool`, and `MenuItem` changed. `labelled`
and every other function stay.

## 0.8.0 – 2026-12-12

The feature `mcp` runs on laravel-rust-mcp-access 0.8. A minor release although nothing else changes: the tools take
its `McpHolder` and `Tool`, so the package and the application have to share one version of it.

### Upgrading

1. Raise this dependency to `0.8`, and with `mcp` laravel-rust-mcp-access to `0.8` in the same step, together with every
   other package of the application that runs on it (laravel-rust-authentication 0.14 and laravel-rust-monitor 0.8):
   with two versions of laravel-rust-mcp-access the application doesn't compile. Its own notes say what changes for the
   endpoint: a client signs in to read and asks for writing when a tool needs it, and a refused host or origin gets a
   JSON-RPC error. The log and its pages stay as they are.

### Changed

- Requires laravel-rust-mcp-access 0.8 with `mcp`.

## 0.7.0 – 2026-12-12

The feature `mcp` runs on laravel-rust-mcp-access 0.7. A minor release although nothing else changes: the tools take
its `McpHolder` and `Tool`, so the package and the application have to share one version of it.

### Upgrading

1. Raise this dependency to `0.7`, and with `mcp` laravel-rust-mcp-access to `0.7` in the same step, together with every
   other package of the application that runs on it (laravel-rust-authentication 0.13 and laravel-rust-monitor 0.7):
   with two versions of laravel-rust-mcp-access the application doesn't compile. Its own notes say what changes for the
   endpoint.
2. With `ui`, run `laravel audit:ui`, so the pages are those of the new version.

### Changed

- Requires laravel-rust-mcp-access 0.7 with `mcp`.

## 0.6.0 – 2026-12-11

The pages' props are Rust types that `wayfinder:generate` writes into the application's TypeScript, so a page reads
exactly what the server sends.

### Upgrading

1. With `ui`, add [`laravel-rust-wayfinder`](https://crates.io/crates/laravel-rust-wayfinder) 0.3 to the application
   and register its `WayfinderServiceProvider`, if it doesn't have them yet.
2. Run `laravel audit:ui`, then `laravel wayfinder:generate`: the pages import their types from `@/wayfinder/pages`.
3. With `mcp`, raise `laravel-rust-mcp-access` to 0.6 in the same step: the log's tools take its areas.

### Changed

- The pages `vendor/audit/Index` and `vendor/audit/Show` derive `laravel_rust_wayfinder::Page`; their props and the
  JSON they send stay the same. `ui` brings `typescript` along.
- `vendor/audit/types.ts` is gone: its types (`AuditShownEntry`, `AuditQuery`, …) come from `@/wayfinder/pages`, with
  `AuditPages` for the links to the pages before and after. `laravel audit:ui` removes the old file.
- Requires `laravel-rust-mcp-access` 0.6 with `mcp`.

## 0.5.0 – 2026-12-10

Changes of many records by a query are on record: an entry for each record, as one batch, with the query's condition.

### Upgrading

1. Run `laravel migrate`. One migration adds `batch_id` and `batch_size` to `audit_entries`; the other builds their
   index outside a transaction, so that PostgreSQL keeps taking entries meanwhile. Should that build fail, drop the
   index `audit_entries_batch_id_id_index` before you migrate again.
2. `AuditFilter` has a field more, `batch`. A filter written out field by field ends in `..AuditFilter::default()`.
3. With `ui`, run `laravel audit:ui`: the pages show and filter a batch.
4. An application that translates the names of an entry's context adds `audit.context.condition`.
5. A delete or update by query that you wrote down with `audit_deleted` or `audit_updated` in a loop can run through
   `delete_many` or `update_many`; rows that SQL returns, through `audit_deleted_many`.

### Added

- `delete_many(query)` and `update_many(query, |rows| update!(rows { .. }))`: inside one transaction they lock the
  rows the query matches in the order of their keys, change exactly those, and write an entry for each record, 500 to
  a statement. Each entry keeps the query's condition as SQL with placeholders under `condition`, never the values
  bound to it. A change that changes no record writes nothing. `.with(name, value)` adds to the context, and
  `UpdateMany::masked(column)` records a masked column the update sets. When the database ends one for a deadlock, as
  MySQL and MariaDB can for two changes on the same rows, it runs again from the start, up to three times in all. A
  model on a connection of its own is locked and changed in a transaction on that connection; its entries are written
  on the log's connection as the change's last step.
- `audit_deleted_many(&rows)`: the entries for rows that SQL deleted and returned, as one batch, one statement for each
  500 instead of one for each row.
- `Batch` and `AuditEntry::batch`: the id of the change an entry is part of, and the number of records it changed,
  which is the number of its entries. The pages, the
  MCP tool `audit_entries_list` and `audit:list --batch` narrow down to one.

### Changed

- `AuditFilter` has the field `batch`.

## 0.4.0 – 2026-12-09

The package runs on laravel-rust 0.3, whose own database drivers replace sqlx.

### Upgrading

1. Upgrade the application to laravel-rust 0.3 first, as its `docs/upgrade.md` describes, and raise this dependency
   to `0.4` in the same step: the earlier releases of this package need laravel-rust 0.2.
2. Nothing changes in how you use the package. Its migrations take the framework's renamed `Transaction`
   and run unchanged, under the names they had, so `laravel migrate` runs none of them again.
3. Which names hold a secret is the list all of this author's packages share now, and it holds more names: every name
   that contains `signature`, `session`, `sessid`, `api_key`, `apikey` or `private_key`, with `-` and `.` read as `_`,
   such as `session_count`, `last_session_at`, `signature_required`, `api_key_id`, `apikey_hint` or `private_key_path`;
   `apikey` counted before only as a whole name. A column of such a name that you record with its values keeps the
   application from starting, with a message that names it. Record it with `Audited::masked` instead, leave it out of
   `Audited::columns`, or, if it holds no secret, name it in
   `.secret_names(SecretNames::default().except(["session_count"]))`.
4. A field you renamed only so the log would keep it, such as `reset_by_mail` for `password_reset`, can take its name
   back with `except`.

### Added

- `AuditServiceProvider::secret_names(SecretNames)`, with `SecretNames` re-exported from `laravel-rust-support`: the
  application names parts of names that are secrets too (`also(["iban"])`) and names that only look like one
  (`except(["password_reset"])`). They count for models, `changed`, `with` and values at any depth, and for the check
  when the application starts, whichever order the provider names them in.
- `audit_read(&model)` and the built-in action `Action::READ` (`read`): an entry that someone read a record, such as
  an export or a support view, naming who and which record, never what it holds. An application that translates the
  actions adds `audit.actions.read`.

### Changed

- Requires laravel-rust 0.3; with the `mcp` feature, laravel-rust-mcp-access 0.5.
- Which names hold a secret comes from `laravel-rust-support`, the list the MCP log, the monitor and the developer
  tools share. It removes everything the own list did, and more: `signature`, `session`, `sessid`, `api_key`,
  `apikey` and `private_key` anywhere in a name (`session_id`, `x-hub-signature-256`, `private_key_pem`).
- `laravel audit:ui` and `assert_ui_current` come from the same crate, with the same messages. Where they differ: a
  file the command can't write, read or remove is an error line and exit code 1, as a missing component is, instead
  of failing the command; a file where the command needs a folder is named as in the way, instead of failing with
  "Not a directory"; a package folder that can't be read fails `assert_ui_current`, where it was passed over; a page
  reached through a symbolic link counts as outdated, as the command won't write through it.

### Semver

A minor release: the framework's types are part of the public API, and they are those of laravel-rust 0.3. Every
function of the package and its signature stay.

## 0.3.2 – 2026-12-09

### Documentation

- The README says under Limitations that the switch holds `true` or `false`: the framework counts any other
  value stored for `audit` in the `features` table as on. Change it only through `audit:enable`/`audit:disable` or
  `activate()`/`deactivate()`, not with `laravel::feature`, which would leave the gap unnamed.

## 0.3.1 – 2026-12-09

### Fixed

- An `action`, `subject` or `actor` with a control character inside, such as a NUL, is left out of the filter like a
  value that doesn't parse: on the log's page, in `audit_entries_list` and in `audit:list`. Before, it reached the
  database, which refuses a NUL, and the request ended in an internal error.

## 0.3.0 – 2026-12-08

**Switched off, the log records nothing.** Until 0.2 the switch only hid the pages and the tools, and recording went
on. Now `deactivate()` stops the log as a whole; the entries written before stay, and the gap is on record.

### Upgrading

1. Raise the dependency to `0.3`. With the feature `mcp`, raise laravel-rust-mcp-access and laravel-rust-api-tokens to
   `0.4` along with it; their changelogs say what a holder and an administration now answer.
2. If your installation needs a log that never stops, don't switch it off: `deactivate()` now ends the recording, not
   only the pages. Switch it only through `activate()`/`deactivate()` or `audit:enable`/`audit:disable`, which write
   who switched; `feature::deactivate` would leave the gap unnamed.
3. Show the log in your menu with `menu::<User>().await?` instead of a link of your own, if you like.

### Added

- `menu::<U>()`: the log's page for the application's menu, none while it is off.
- `prune_daily_at` on the provider: when `audit:prune` runs, 03:23 UTC unless set.
- The log's MCP tools are missing from `tools/list` while it is off, through laravel-rust-mcp-access's
  `Tool::is_switched_on`; `mcp::attributed` keeps the switch of each tool it wraps.

### Changed

- Off, no entry is written: neither the model writes the log watches nor the application's own `audit(...)` calls.
  `deactivate()` writes `audit.switched` before it switches off, `activate()` after it switches on, so the gap is
  named on both ends. `audit:disable` says so.
- The switch's routes check through the framework's `RequireFeature`, in front of `Authenticate`, as before.
- Requires laravel-rust-mcp-access 0.4 with `mcp`.

## 0.2.0 – 2026-12-07

Updating from 0.1.1: with the feature `mcp`, raise laravel-rust-mcp-access to `0.3` and laravel-rust-api-tokens to `0.3`
along with it, and run `laravel migrate` for the column the API tokens gain. Without the feature nothing changes.

### Changed

- The feature `mcp` takes laravel-rust-mcp-access 0.3. Its tools and `mcp::attributed` take that package's types, so
  this is a breaking release for applications with the feature, though their code doesn't change.

## 0.1.1 – 2026-12-06

### Added

- `audit_deleted(&model)` and `audit_updated(&before, &after)`: an entry for a write by query, which fires no model
  event, with every column the model names, as a watched write has them; `updated` only those whose value differs, and
  `PendingEntry::has_changes` to tell whether any did.
- The pages show a switch as on or off and a list of texts or numbers separated by commas, in the reader's language
  (`audit.values.on`, `audit.values.off`, `audit.values.empty`), instead of `true`, `false` and JSON. Run
  `laravel audit:ui`.
- An empty value (`null`) shows as no value, as before a create or after a delete, instead of the text `null`.
- `AuditTerm::Value`: an application that stores a value as a key, such as a permission's name or a state, has it said
  in the reader's language when the entry is shown, on the pages and through the MCP tools. By default a value is
  shown as it is stored.
- `AuditTerm::Context`: the names of an entry's context in the reader's words, sent as `context_labels`; the page
  shows them instead of the raw names.
- The pages show a point in time stored as a value, such as an expiry, in the reader's language and time zone, as
  they show when the entry was written, instead of the ISO text. Run `laravel audit:ui`.
- The README shows how a package's events, such as those of laravel-rust-permissions, laravel-rust-api-tokens and
  laravel-rust-mcp-access, become entries.

### Changed

- The `mcp` feature takes laravel-rust-mcp-access 0.2.4.

### Upgrading

- Every text value of a change now passes through `AuditViewer::translate` as an `AuditTerm::Value` before it is
  shown. A `translate` that answers each term with its key's translation, and gives back the key when there is none,
  would show `audit.values.<kind>.<field>.<value>` instead of the value: fall back to `term.english()` for a key
  without a translation, as the guide's example does.
- Run `laravel audit:ui` for the pages' new way of showing points in time and the names of the context.

## 0.1.0 – 2026-12-06

### Added

- `AuditServiceProvider` with `audit::<M>()`, `actions`, `keep_for` (365 days unless set, at least 30) and
  `without_ip`; what it is given is checked when the application boots.
- The table `audit_entries`, with checks that an actor's type, id, name and token fit together, and indexes for the
  newest entries, a record's entries, an actor's entries and an action's entries.
- `Auditable` and `Audited`: the columns of a model the log records, by its typed columns, some only as changed;
  `Audited::names` lists them.
- An entry for each create, update and delete of a watched model, written inside the transaction of the change:
  inside `db::transaction` the two are kept or rolled back together, outside one the change is stored first.
  A column recorded with its values whose name looks like a secret stops the boot.
- `audit(action)` for an application's own actions, with `changed`, `masked` and `with`; fields and context under
  names that look like secrets are masked or removed at any depth, long values shortened, control characters and
  direction marks replaced; the pages isolate every text from an entry, also in titles and breadcrumbs, so a row
  written past the log can't turn the text around it.
- `Actor` (account, token, guest, console, schedule, system) with its constructors and `act_as`; middleware on the
  `web` and `api` groups notes the request's ID and, unless switched off, its address, in the `web` group the
  signed-in account and in the `api` group a guest; a scheduled task's entries name the task, and a job acts as
  whoever dispatched it.
- `AuditViewer` and `AuditTerm`: who may read the log, and its words in the reader's language.
- The routes `/audit` and `/audit/{audit_entry}`, as JSON and, with `ui`, as Inertia pages in German and English,
  with filters by record, actor, action and days, paged by cursor; `laravel audit:ui` and `assert_ui_current`.
- With `mcp`, the read-only tools `audit_entries_list` and `audit_entry_show` on laravel-rust-mcp-access, and
  `AuditHolder`, which names the person behind a token and describes the tools in the holder's language;
  `mcp::attributed` names a token's holder and the token for every tool of the application.
- With `typescript`, `ts_rs::TS` for `Actor`, `AuditEntry`, `Subject` and `FieldChange`, and the pages' own types
  held to the Rust ones by a test.
- `audit:list`, `audit:enable`, `audit:disable` and `audit:prune`, scheduled daily on one runner, which alone deletes
  from the log, and only what is older than it keeps; `activate`, `deactivate` and `is_active` for the application's own code. Switching the pages is itself written to
  the log; recording never stops.
