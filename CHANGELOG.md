# Changelog

All notable changes to this crate are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows [Semantic Versioning](https://semver.org).

## [0.1.0] - 2026-12-06

### Added

- `AuditServiceProvider` with `audit::<M>()`, `actions`, `keep_for` (365 days unless set, at least 30) and
  `without_ip`; what it is given is checked when the application boots.
- The table `audit_entries`, with checks that an actor's type, id, name and token fit together, and indexes for the
  newest entries, a record's entries, an actor's entries and an action's entries.
- `Auditable` and `Audited`: the columns of a model the log records, by its typed columns, some only as changed.
- An entry for each create, update and delete of a watched model, written inside the transaction of the change.
- `audit(action)` for an application's own actions, with `changed`, `masked` and `with`; fields and context under
  names that look like secrets are masked or removed, long values shortened.
- `Actor` (account, token, guest, system) with `act_as`; middleware on the `web` and `api` groups notes the
  request's ID and, unless switched off, its address, and in the `web` group the signed-in account.
- `AuditViewer` and `AuditTerm`: who may read the log, and its words in the reader's language.
- The routes `/audit` and `/audit/{audit_entry}`, as JSON and, with `ui`, as Inertia pages in German and English,
  with filters by record, actor, action and days, paged by cursor; `laravel audit:ui` and `assert_ui_current`.
- With `mcp`, the read-only tools `audit_entries_list` and `audit_entry_show` on laravel-rust-mcp-access, and
  `AuditHolder`, which names the person behind a token and describes the tools in the holder's language.
- `audit:list`, `audit:enable`, `audit:disable` and `audit:prune`, scheduled daily on one runner; `prune_before`,
  `activate`, `deactivate` and `is_active` for the application's own code. Switching the pages is itself written to
  the log; recording never stops.
