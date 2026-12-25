# Laravel Rust Audit

Ein Audit-Log für Anwendungen mit [Laravel for Rust](https://github.com/laravel/rust-framework): wer was an welchem
Datensatz geändert hat und wann, mit dem alten und neuen Wert jeder Spalte, in der eigenen Datenbank der Anwendung.

Das ist ein Community-Paket. Laravel stellt es nicht her, pflegt es nicht und befürwortet es nicht.

[![crates.io](https://img.shields.io/crates/v/laravel-rust-audit.svg)](https://crates.io/crates/laravel-rust-audit)
[![docs.rs](https://img.shields.io/docsrs/laravel-rust-audit)](https://docs.rs/laravel-rust-audit)
[![CI](https://github.com/bastianhenneberg/laravel-rust-audit/actions/workflows/ci.yml/badge.svg)](https://github.com/bastianhenneberg/laravel-rust-audit/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/crates/l/laravel-rust-audit.svg)](LICENSE)

[English](README.md)

![Ein Eintrag im Audit-Protokoll: wer die Rechte einer Rolle geändert hat, von wo, vorher und nachher](https://raw.githubusercontent.com/bastianhenneberg/laravel-rust-audit/main/docs/images/audit-entry.png)

- **Jedes beobachtete Schreiben, mit seiner Transaktion.** Anlegen, Ändern und Löschen eines Models, das du nennst,
  schreibt einen Eintrag; innerhalb von `db::transaction` bleiben eine Änderung und ihr Eintrag zusammen oder werden
  zusammen zurückgerollt. Mach deshalb jede solche Änderung in einer; `require_transaction` macht aus einer ohne
  Transaktion beim Entwickeln und Testen einen Fehler.
- **Nur die Spalten, die du nennst**, über die typisierten Spalten des Models. Ein Passwort kommt maskiert hinein: Das
  Log hält fest, dass es sich geändert hat, nie, was es enthält.
- **Wer, nicht nur was.** Ein Eintrag nennt das angemeldete Konto, ein Token oder einen Agenten und den Inhaber, einen
  Gast, die Konsole oder eine geplante Aufgabe, mit der ID und Adresse der Anfrage.
- **Auch deine eigenen Aktionen**, etwa das Einschalten eines Moduls, einmal deklariert und beim Start der Anwendung
  geprüft.
- **Begrenzt aufbewahrt**: 365 Tage, wenn du nichts anderes wählst, täglich in Stapeln gelöscht.
- **Deine Benutzer, deine Regeln.** Dein Benutzertyp sagt, wer das Log lesen darf; alle anderen bekommen `404`.
- **Seiten, JSON, Konsole und MCP**, alle auf denselben Funktionen: Inertia-Seiten mit dem Feature `ui`, und die
  Werkzeuge des Logs für [`laravel-rust-mcp-access`](https://crates.io/crates/laravel-rust-mcp-access) mit `mcp`.

## Schnellstart

Laravel for Rust 0.5 · Rust 1.99. Du brauchst einen Datenbanktreiber und die Tabelle `features` des Frameworks
(`laravel::feature::table!()`), die eine neue Anwendung nicht hat, und ein User-Model mit einer `i64`-ID (die einer
neuen Anwendung ist `u64`); für die Seiten (`ui`) Inertia mit React, `laravel-rust-wayfinder` 0.5 mit seinem Provider,
die shadcn/ui-Komponenten, die `laravel audit:ui` nennt, und eine eigene `DataTable`-Komponente, die die Seiten über
`<AuditUi DataTable={…}>` bekommen.

```sh
cargo add laravel-rust-audit --features ui
```

Ein Model beobachten und die Seiten unter einem Präfix deiner Wahl einhängen:

```rust
use laravel_rust_audit::AuditServiceProvider;

providers.add(AuditServiceProvider::<User>::new().audit::<User>());
routing.web(|route| route.prefix("/admin").group(laravel_rust_audit::routes::<User>));
```

Die Spalten nennen, die es festhält, und wer das Log lesen darf:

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
laravel audit:ui             # schreibt die Seiten nach resources/js
laravel wayfinder:generate   # schreibt die Prop-Typen der Seiten
laravel migrate
```

Die [Anleitung auf docs.rs](https://docs.rs/laravel-rust-audit) richtet alles Schritt für Schritt ein (auf Englisch):
Aktionen, Änderungen vieler Datensätze, Ereignisse anderer Pakete, Datenschutz, die Seiten und die MCP-Werkzeuge, und
sagt, was das Log nicht sieht. [UPGRADING.md](UPGRADING.md) hat die Schritte von jeder früheren Version.

## Andere Audit-Logs

[`laravel-rust-auto-audit`](https://crates.io/crates/laravel-rust-auto-audit) schreibt ebenfalls eine Zeile für jedes
angelegte, geänderte oder gelöschte Model, in derselben Transaktion wie die Änderung; seine Version 0.3 ist für
laravel-rust 0.3. Dieses Paket hält nur die Spalten fest, die du nennst, besteht darauf, dass eine Spalte mit dem Namen
eines Geheimnisses maskiert ist, entfernt solche Felder von selbst aus dem Kontext, lässt deine Anwendung sagen, wer das
Log liest, und hält auch Aktionen und die Ereignisse anderer Pakete fest, mit Seiten und MCP-Werkzeugen zum Lesen.

## Stand

Früh und in Bewegung mit Laravel for Rust (0.x). Eine Minor-Version kann bestehenden Code brechen; jeder Bruch steht im
[CHANGELOG](CHANGELOG.md), mit den Schritten zum Umstieg. Sicherheitskorrekturen gibt es für die neueste Minor-Version:
Sicherheitslücken bitte vertraulich melden, wie in [SECURITY.md](SECURITY.md) beschrieben.

## Lizenz

MIT, siehe [LICENSE](LICENSE).
