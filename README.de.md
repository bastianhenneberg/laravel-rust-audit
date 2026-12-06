# Laravel Rust Audit

Ein Änderungsprotokoll für Anwendungen mit [Laravel for Rust](https://laravel.com/rust/docs): wer hat was an welchem Datensatz geändert, und wann, mit dem alten und neuen Wert jeder Spalte, in der eigenen Datenbank der Anwendung, so lange sie es festlegt.

Dies ist ein Community-Paket. Es wird nicht von Laravel erstellt, gepflegt oder empfohlen. English: [README.md](https://github.com/bastianhenneberg/laravel-rust-audit/blob/main/README.md).

```rust,ignore
use laravel_rust_audit::AuditServiceProvider;

providers.add(AuditServiceProvider::<User>::new().audit::<User>().audit::<Team>());
routing.web(|route| route.prefix("/admin").group(laravel_rust_audit::routes::<User>));
```

- **Jede beobachtete Änderung, in ihrer Transaktion.** Anlegen, Ändern und Löschen eines genannten Models schreibt einen Eintrag in derselben Transaktion; Änderung und Eintrag bleiben zusammen oder werden zusammen zurückgerollt.
- **Nur die genannten Spalten.** Ein Model nennt die Spalten, die zählen, über seine typisierten Spalten: Ein Tippfehler kompiliert nicht, und eine später hinzugefügte Spalte bleibt draußen, bis jemand sie nennt. Ein Passwort kommt maskiert hinein: Das Protokoll hält fest, dass es sich geändert hat, nie, was es enthält.
- **Wer, nicht nur was.** Ein Eintrag nennt das angemeldete Konto, ein Token und seinen Inhaber, einen Gast oder das System, mit dem Namen von damals, dazu ID und Adresse der Anfrage.
- **Auch eigene Aktionen.** Was keine Model-Änderung ist, etwa das Einschalten eines Moduls, schreibt die Anwendung mit `audit(action)`; ihre Aktionen meldet sie einmal an, geprüft beim Start.
- **Befristet aufbewahrt.** 365 Tage, wenn nichts anderes festgelegt ist, täglich in Stapeln gelöscht.
- **Eure Nutzer, eure Regeln.** Das Protokoll kennt keine Rollen: Euer Nutzertyp sagt, wer es lesen darf. Allen anderen antworten Seiten und Werkzeuge mit `404`, bevor sie Eingaben lesen.
- **Seiten, JSON, Konsole und MCP.** Dieselben Funktionen hinter den Inertia-Seiten, den JSON-Antworten, den `audit:*`-Befehlen und, mit `mcp`, den Werkzeugen für MCP-Clients.

## Voraussetzungen

- Rust 1.99 oder neuer
- `laravel-rust` 0.2 mit einem Datenbanktreiber und der Tabelle `features` (`laravel::feature::table!()`), in der der Schalter der Seiten liegt
- PostgreSQL, MySQL 8.4, MariaDB 11.8 oder SQLite; die Tests laufen auf allen vier

| Feature | Standard | Was es tut |
| --- | --- | --- |
| `ui` | nein | Die Seiten, mit Inertia gerendert, und `laravel audit:ui`. Ohne antworten dieselben Routen mit JSON. |
| `mcp` | nein | Die Werkzeuge des Protokolls für MCP-Clients, auf [`laravel-rust-mcp-access`](https://crates.io/crates/laravel-rust-mcp-access) 0.2.3 oder neuer. |

## 1. Installieren

```sh
cargo add laravel-rust-audit                    # Aufzeichnen, JSON-Routen, Konsole
cargo add laravel-rust-audit --features ui      # mit den Seiten
cargo add laravel-rust-audit --features ui,mcp  # und den Werkzeugen für MCP-Clients
```

Mit `ui` danach `laravel audit:ui` ausführen: Es schreibt die Seiten nach `resources/js` (siehe [Seiten](#seiten)). Sie bauen auf den [shadcn/ui](https://ui.shadcn.com)-Komponenten `badge` und `button` der Anwendung auf; fehlt eine, schreibt der Befehl nichts und nennt die fehlenden:

```sh
npx shadcn@latest add badge button
```

## 2. Provider registrieren

```rust,ignore
use laravel::prelude::*;
use laravel_rust_audit::{Action, AuditServiceProvider};

pub const MODULE_SWITCHED: Action = Action::new("modules.switched");

Application::configure().with_providers(|providers| {
    providers.add(
        AuditServiceProvider::<User>::new()
            .audit::<User>()
            .audit::<Team>()
            .actions(&[MODULE_SWITCHED]),
    );
});
```

`User` ist der Nutzertyp, der das Protokoll liest und sich an den Seiten anmeldet.

| Einstellung | Was sie tut |
| --- | --- |
| `audit::<M>()` | Schreibt einen Eintrag für jedes Anlegen, Ändern und Löschen von `M`. |
| `actions(&[...])` | Die Aktionen, die die Anwendung selbst mit `audit` schreibt. Jeder Name besteht aus Kleinbuchstaben, Ziffern und `_` in Teilen mit `.` dazwischen, ist einmal angemeldet und keiner der eigenen des Protokolls (`created`, `updated`, `deleted`, `audit.switched`); sonst startet die Anwendung nicht. |
| `keep_for(dauer)` | Wie lange Einträge aufbewahrt werden, mindestens 30 Tage; ohne Angabe 365. |
| `without_ip()` | Bewahrt keine Adresse der Anfrage auf, nur ihre ID. |

Der Provider hängt an die Gruppen `web` und `api` eine Middleware, die sich ID und Adresse der Anfrage merkt, und in der Gruppe `web`, wer angemeldet ist; über die ID gehört ein Eintrag zu den Logs der Anfrage und zu dem, was andere Pakete wie laravel-rust-mcp-access dazu festgehalten haben. Er plant `audit:prune` täglich um 03:23 auf einem Runner; der Scheduler läuft also wie gewohnt.

## 3. Migrieren

```sh
laravel migrate
```

Das legt `audit_entries` an.

## 4. Sagen, was zählt und wer lesen darf

`Auditable` für jedes beobachtete Model umsetzen: den Namen, den das Protokoll für einen Datensatz zeigt, und die Spalten, die es aufzeichnet.

```rust,ignore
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
```

Eine Spalte mit Werten braucht einen Typ, der sich serialisieren lässt; ein Geheimnis wie `PasswordHash` des Frameworks tut das nicht und kommt mit `masked` hinein. Das Protokoll nennt ein Model über seinen Morph-Namen (`#[model(morph = "...")]`, sonst der Name des Structs in snake_case) und seinen Schlüssel.

`AuditViewer` für den Nutzertyp umsetzen. Das Protokoll fragt ihn auf jeder Seite, in jeder Funktion und jedem Werkzeug zuerst, damit der Entzug des Rechts sofort wirkt:

```rust,ignore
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
```

`translate` gibt eine Aktion, eine Art von Datensatz, eine Spalte oder die Beschreibung eines Werkzeugs in der Sprache des Lesers, unter den Schlüsseln `audit.actions.<aktion>`, `audit.kinds.<art>`, `audit.fields.<art>.<feld>` und `audit.mcp.<werkzeug>`. Ohne schreibt das Protokoll die Namen auf Englisch aus: aus `is_super_admin` wird `Is super admin`.

## 5. Seiten einhängen

```rust,ignore
routing.web(|route| {
    route.prefix("/admin").group(laravel_rust_audit::routes::<User>);
});
```

Unter dem gewählten Präfix liegen `/audit` (die Einträge, neueste zuerst, 50 je Seite) und `/audit/{audit_entry}` (ein Eintrag). Gäste schicken sie über `Authenticate` des Frameworks zur Anmeldung, allen, denen `may_read_audit` es verwehrt, antworten sie mit `404`. Wer JSON verlangt, bekommt JSON, mit oder ohne `ui`.

Die Liste lässt sich über die Abfrage eingrenzen: `subject=user:5` (ein Datensatz), `actor=user:5`, `actor=guest` oder `actor=system` (wer gehandelt hat), `action=updated` sowie `from` und `to` (Tage, `to` eingeschlossen). Was sich nicht lesen lässt, bleibt weg und wird so angezeigt. Geblättert wird mit einem Cursor, `next_page_url` und `previous_page_url`, damit eine Seite beim millionsten Eintrag so schnell ist wie beim ersten.

## 6. Der Schalter

Nach der Installation sind die Seiten an. Der Feature-Flag `audit` blendet sie für die ganze Installation aus:

```sh
laravel audit:disable
laravel audit:enable
```

Aus eigenem Code tun `laravel_rust_audit::activate()`, `deactivate()` und `is_active()` dasselbe. **Das Aufzeichnen hört nie auf**: Der Schalter blendet nur Seiten und Werkzeuge aus, und das Umschalten selbst wird protokolliert, als `audit.switched`.

## Eigene Einträge schreiben

Was keine Model-Änderung ist, schreibt die Anwendung selbst, mit einer angemeldeten Aktion:

```rust,ignore
use laravel_rust_audit::{Subject, audit};

audit(MODULE_SWITCHED)
    .on(Subject::named("module", "crm").labelled("CRM"))
    .changed("active", false, true)
    .with("reason", "trial")
    .await?;
```

`on` nimmt auch ein Model (`.on(&team)`). `changed` hält den alten und neuen Wert eines Felds fest, `masked` nur, dass es sich geändert hat; ein Feld, dessen Name nach einem Geheimnis aussieht (`password`, `token`, `api_key`, …), wird von selbst maskiert. `with` fügt Zusammenhang hinzu; der Wert eines Geheimnisses wird zu `[removed]`. Eine nicht angemeldete Aktion zu schreiben schlägt fehl.

## Wer gehandelt hat

In einer Anfrage der Gruppe `web` das angemeldete Konto oder ein Gast. In einem Konsolenbefehl, einer geplanten Aufgabe oder einem daraus gestarteten Job das System. Ein Job behält den Handelnden der Anfrage, die ihn eingereiht hat.

Code, der einen Aufrufer anders anmeldet, etwa über ein API-Token, nennt ihn mit `act_as`:

```rust,ignore
use laravel_rust_audit::{Actor, act_as};

act_as(&Actor::Token {
    kind: "user".to_owned(),
    id: user.id,
    name: user.name.clone(),
    token_id: token.id,
    token_name: token.name.clone(),
});
```

## Datenschutz

Ein Änderungsprotokoll enthält personenbezogene Daten, also hält es so wenig fest wie möglich:

- **Nur genannte Spalten.** Eine Spalte wird nur aufgezeichnet, wenn ihr Model sie nennt; eine maskierte nur als geändert.
- **Keine Geheimnisse im Zusammenhang.** Werte unter Namen, die nach Geheimnissen aussehen, werden zu `[removed]`; lange Texte werden auf 1000 Zeichen gekürzt, Namen auf 255.
- **Die Adresse, wenn gewünscht.** Ein Eintrag behält ID und Adresse der Anfrage, damit sich eine Änderung in den Logs einer Anfrage zuordnen lässt; `without_ip()` behält nur die ID.
- **Namen wie damals.** Ein Eintrag behält den Namen des Datensatzes und des Handelnden zum Zeitpunkt, damit er lesbar bleibt, wenn beide fort sind, bis der Eintrag am Ende seiner Frist gelöscht wird.
- **Eine Frist.** 365 Tage, wenn nichts anderes festgelegt ist; `audit:prune` löscht ältere Einträge täglich. Ein Eintrag wird als Ganzes gelöscht, mit Adresse und Namen.

Die Datenschutzerklärung sollte sagen, was das Protokoll aufbewahrt, wie lange und wozu.

## Gegen Manipulation

Das Protokoll schreibt Einträge und löscht alte; es ändert nie einen. Gebt dem Datenbanknutzer der Anwendung `INSERT`, `SELECT` und `DELETE` auf `audit_entries` und kein `UPDATE`, dann kann nicht einmal die Anwendung einen Eintrag nachträglich ändern. Wer die Rechte der Datenbank selbst hat, kann es weiterhin; ein Protokoll, das beweist, dass niemand es angefasst hat, braucht einen Speicher außerhalb der Datenbank.

## Seiten

Mit dem Feature `ui` kommen die Seiten mit dem Crate. Nach der Installation und nach jedem Update `laravel audit:ui` ausführen: Es schreibt sie nach `resources/js/pages/vendor/audit` und `resources/js/vendor/audit`, ersetzt, was eine frühere Version geschrieben hat, und Vite baut sie mit den eigenen Seiten. Die Dateien einchecken.

Die Seiten zeichnen ihre Liste mit der Tabelle der Anwendung. Sie wird ihnen einmal übergeben, um jede Seite:

```tsx
import { AuditUi } from '@/vendor/audit/ui';

<AuditUi DataTable={DataTable}>{page}</AuditUi>;
```

Die Tabelle bekommt die Spalten, Zeilen, `query` und Filter (`select` und `date`), die die Seiten ihr geben; die Links zur Seite davor und danach zeichnen die Seiten selbst, weil ein Cursor keine Seitenzahlen kennt.

Der Befehl ersetzt und entfernt nur Dateien, die mit seiner Zeile `// Generated by laravel-rust-audit …` beginnen. Eine eigene Datei, wo eine Seite hingehört, oder ein symbolischer Link auf dem Weg hält ihn an, bevor er etwas schreibt, mit einer Meldung, die den Pfad nennt. Die Texte der Seiten gibt es auf Deutsch und Englisch (`vendor/audit/i18n`); jeder Text lässt sich unter demselben Schlüssel in den Übersetzungen überschreiben, die die Seiten teilen.

## MCP

Mit `mcp` liefert `laravel_rust_audit::mcp::tools(area)` die Werkzeuge des Protokolls für einen Bereich der [`laravel-rust-mcp-access`](https://crates.io/crates/laravel-rust-mcp-access)-Einrichtung: `audit_entries_list` und `audit_entry_show`. Beide lesen nur. Legt sie in einen Bereich, den nur erreicht, wer das Protokoll lesen darf, damit niemand sonst sie aufgelistet sieht.

Der Token-Inhaber nennt die Person hinter einem Token über `AuditHolder`. Ein Inhaber, der keine Person ist, etwa ein Dienstkonto, findet nichts:

```rust,ignore
use laravel_rust_audit::mcp::AuditHolder;

impl AuditHolder for User {
    type Viewer = User;

    fn audit_viewer(&self) -> Option<&User> {
        Some(self)
    }
}

let mut tools = my_tools();
tools.extend(laravel_rust_audit::mcp::tools::<User>(Area::Admin));
```

Jedes Werkzeug fragt `may_read_audit`, bevor es seine Argumente liest, und antwortet allen, die nicht lesen dürfen, mit „nicht gefunden“. `audit_entries_list` nimmt die Filter der Seite und antwortet mit `entries`, `next` (der `cursor` der nächsten Seite), `query` und `actions`; `audit_entry_show` nimmt eine `id`. Die Beschreibungen der Werkzeuge sind `AuditTerm::Tool`-Begriffe, die `AuditHolder::describe` übersetzt, ohne Weiteres über `translate` der Person; wer es überschreibt, beschreibt sie auch einem Dienstkonto in seiner Sprache.

## Konsole

| Befehl | Was er tut |
| --- | --- |
| `audit:list` | Listet die neuesten Einträge; `--subject`, `--actor`, `--action` und `--limit` (25) grenzen ein. |
| `audit:enable`, `audit:disable` | Blendet Seiten und Werkzeuge für die ganze Installation ein oder aus. Aufgezeichnet wird weiter. |
| `audit:prune` | Löscht Einträge, die älter sind als die Frist, in Stapeln. Täglich geplant. |
| `audit:ui` | Schreibt die Seiten nach `resources/js` (mit `ui`). |

## Aktualisieren

Nach `cargo update` mit `ui` `laravel audit:ui` ausführen, damit die Seiten in `resources/js` zur neuen Version passen; `assert_ui_current` schlägt fehl, bis das geschehen ist.

## Grenzen

- **Änderungen ohne Model-Ereignisse werden nicht aufgezeichnet.** Ein Massen-`update!` auf eine Abfrage, `insert`, `upsert`, ein Schreiben in `model::without_events` oder mit `.quietly()` löst kein Ereignis aus, also sieht das Protokoll nichts. Solche Änderungen selbst mit `audit` schreiben.
- **Eine Transaktion macht es atomar.** In einer Transaktion bleibt ein Eintrag mit seiner Änderung oder wird mit ihr zurückgerollt. Außerhalb ist die Änderung schon gespeichert, wenn der Eintrag geschrieben wird; schlägt das Schreiben des Eintrags fehl, bleibt die Änderung ohne ihn. Änderungen, die nachweisbar sein müssen, in eine Transaktion legen.
- **Nur, was geschehen ist.** Abgelehnte Versuche werden nicht geschrieben; die stehen in den Logs des Frameworks und der Anwendung.
- **Anmelden und Handeln in einer Anfrage.** Das Konto wird zu Beginn der Anfrage festgehalten; was eine Anfrage direkt nach dem Anmelden tut, zählt als das eines Gasts.
- **Andere Zugänge nennen ihren Aufrufer selbst.** Außerhalb der Gruppe `web`, etwa hinter einem API-Token, kennt das Protokoll den Aufrufer erst, wenn dieser Code `act_as` aufruft; bis dahin nennt ein Eintrag das System.

## Entwickeln

```sh
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-features --locked             # braucht eine Datenbank unter DATABASE_URL
cargo test --no-default-features --locked      # der Kern allein
cargo deny check
scripts/rust-like-ci.sh                        # die Rust-Jobs der CI mit den CI-Versionen, in Docker, mit eigenen Datenbanken
npm ci && npm run types:check && npm run check && npm test   # die Seiten, gegen Platzhalter für shadcn/ui
```

## Lizenz

MIT. Siehe `LICENSE`.
