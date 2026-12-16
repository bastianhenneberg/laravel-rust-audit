# Laravel Rust Audit

Ein Änderungsprotokoll für Anwendungen mit [Laravel for Rust](https://laravel.com/rust/docs): wer hat was an welchem Datensatz geändert, und wann, mit dem alten und neuen Wert jeder Spalte, in der eigenen Datenbank der Anwendung, so lange sie es festlegt.

Dies ist ein Community-Paket. Es wird nicht von Laravel erstellt, gepflegt oder empfohlen. English: [README.md](https://github.com/bastianhenneberg/laravel-rust-audit/blob/main/README.md).

**Frühe Version.** Dieses Paket ist jung, seine API kann sich bis 1.0 noch ändern. Die Versionen folgen semver: Eine Änderung, die bestehenden Code bricht, kommt mit einer neuen Minor-Version (0.x) und einem Eintrag in CHANGELOG.md. Es ist bereits in einer echten Anwendung im Einsatz. Sicherheitslücken bitte vertraulich melden, wie in [SECURITY.md](https://github.com/bastianhenneberg/laravel-rust-audit/blob/main/SECURITY.md) beschrieben.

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

- **Jede beobachtete Änderung, mit ihrer Transaktion.** Anlegen, Ändern und Löschen eines genannten Models schreibt einen Eintrag in der Transaktion, die die Änderung macht; in `db::transaction` bleiben Änderung und Eintrag zusammen oder werden zusammen zurückgerollt. Änderungen, die nachweisbar sein müssen, gehören in eine (siehe [Grenzen](#grenzen)).
- **Nur die genannten Spalten.** Ein Model nennt die Spalten, die zählen, über seine typisierten Spalten: Ein Tippfehler kompiliert nicht, und eine später hinzugefügte Spalte bleibt draußen, bis jemand sie nennt. Ein Passwort kommt maskiert hinein: Das Protokoll hält fest, dass es sich geändert hat, nie, was es enthält. Eine Spalte, deren Name nach einem Geheimnis aussieht, die aber mit ihren Werten aufgezeichnet würde, lässt die Anwendung nicht starten.
- **Wer, nicht nur was.** Ein Eintrag nennt das angemeldete Konto, ein Token und seinen Inhaber, einen Gast, die Konsole, eine geplante Aufgabe oder das System, mit dem Namen von damals, dazu ID und Adresse der Anfrage.
- **Auch eigene Aktionen.** Was keine Model-Änderung ist, etwa das Einschalten eines Moduls, schreibt die Anwendung mit `audit(action)`; ihre Aktionen meldet sie einmal an, geprüft beim Start.
- **Befristet aufbewahrt.** 365 Tage, wenn nichts anderes festgelegt ist, täglich in Stapeln gelöscht.
- **Eure Nutzer, eure Regeln.** Das Protokoll kennt keine Rollen: Euer Nutzertyp sagt, wer es lesen darf. Allen anderen antworten Seiten und Werkzeuge mit `404`, bevor sie Eingaben lesen.
- **Seiten, JSON, Konsole und MCP.** Dieselben Funktionen hinter den Inertia-Seiten, den JSON-Antworten, den `audit:*`-Befehlen und, mit `mcp`, den Werkzeugen für MCP-Clients.

## Voraussetzungen

- Rust 1.99 oder neuer
- `laravel-rust` 0.3 mit einem Datenbanktreiber und der Tabelle `features` (`laravel::feature::table!()`), in der der Schalter des Protokolls liegt
- PostgreSQL, MySQL 8.4, MariaDB 11.8 oder SQLite; die Tests laufen auf allen vier
- Mit `ui`: [`laravel-rust-wayfinder`](https://crates.io/crates/laravel-rust-wayfinder) 0.3 in der Anwendung, für die Typen der Seiten

| Feature | Standard | Was es tut |
| --- | --- | --- |
| `ui` | nein | Die Seiten, mit Inertia gerendert, ihre Props in Rust typisiert für `wayfinder:generate`, und `laravel audit:ui`. Ohne antworten dieselben Routen mit JSON. Bringt `typescript` mit. |
| `mcp` | nein | Die Werkzeuge des Protokolls für MCP-Clients, auf [`laravel-rust-mcp-access`](https://crates.io/crates/laravel-rust-mcp-access) 0.10, und `mcp::attributed`, das bei jedem Werkzeug den Inhaber des Tokens nennt. |
| `typescript` | nein | `ts_rs::TS` für die Typen, die die Seiten zeigen, mit dem Präfix `Audit` (`AuditActor`, `AuditEntry`, …). |

## 1. Installieren

```sh
cargo add laravel-rust-audit                    # Aufzeichnen, JSON-Routen, Konsole
cargo add laravel-rust-audit --features ui      # mit den Seiten
cargo add laravel-rust-audit --features ui,mcp  # und den Werkzeugen für MCP-Clients
cargo add laravel-rust-audit --features ui,mcp,typescript  # und den Seiten-Typen fürs eigene TypeScript
```

Mit `ui` danach `laravel audit:ui` ausführen: Es schreibt die Seiten nach `resources/js` (siehe [Seiten](#seiten)). Sie bauen auf den [shadcn/ui](https://ui.shadcn.com)-Komponenten `badge` und `button` der Anwendung auf; fehlt eine, schreibt der Befehl nichts und nennt die fehlenden:

```sh
npx shadcn@latest add badge button
```

## 2. Provider registrieren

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

`User` ist der Nutzertyp, der das Protokoll liest und sich an den Seiten anmeldet.

| Einstellung | Was sie tut |
| --- | --- |
| `audit::<M>()` | Schreibt einen Eintrag für jedes Anlegen, Ändern und Löschen von `M`. |
| `actions(&[...])` | Die Aktionen, die die Anwendung selbst mit `audit` schreibt. Jeder Name besteht aus Kleinbuchstaben, Ziffern und `_` in Teilen mit `.` dazwischen, ist einmal angemeldet und keiner der eigenen des Protokolls (`created`, `updated`, `deleted`, `audit.switched`); sonst startet die Anwendung nicht. |
| `keep_for(dauer)` | Wie lange Einträge aufbewahrt werden, mindestens 30 Tage; ohne Angabe 365. |
| `without_ip()` | Bewahrt keine Adresse der Anfrage auf, nur ihre ID. |

Der Provider hängt an die Gruppen `web` und `api` eine Middleware, die sich ID und Adresse der Anfrage merkt, und in der Gruppe `web`, wer angemeldet ist; die Einträge einer geplanten Aufgabe nennt er nach der Aufgabe; über die ID gehört ein Eintrag zu den Logs der Anfrage und zu dem, was andere Pakete wie laravel-rust-mcp-access dazu festgehalten haben. Er plant `audit:prune` täglich um 03:23 UTC auf einem Runner, oder zur Zeit, die `prune_daily_at("HH:MM")` setzt; der Scheduler läuft also wie gewohnt.

## 3. Migrieren

```sh
laravel migrate
```

Das legt `audit_entries` an.

## 4. Benutzer anbinden

`AuditViewer` für den Nutzertyp umsetzen. Das Protokoll fragt ihn auf jeder Seite, in jeder Funktion und jedem Werkzeug zuerst, damit der Entzug des Rechts sofort wirkt. Er nimmt einen Nutzer mit einer `i64`-ID (`Authenticatable<Id = i64>`), wie die Einträge sie speichern: Eine Anwendung aus `laravel new --rust` hat `u64`-IDs, die PostgreSQL ohnehin nicht vorzeichenlos speichern kann, also dem Model `i64` geben:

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

Eine Anwendung, die manche Konten vor den anderen verbirgt, etwa ihre Super-Admins, sagt das mit `hidden_in_audit`: Ein Eintrag über eines von ihnen, oder einer, den ein Konto unter ihnen geschrieben hat, fehlt diesem Leser in der Liste und auf der Seite des Eintrags, als gäbe es ihn nicht; die Werkzeuge lassen ihn ebenso weg, und dazu, was `AuditHolder::hidden_through` für ihr Token nennt. Das Protokoll fragt das auf jeder Seite einmal; ohne die Methode ist nichts verborgen.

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

`translate` gibt eine Aktion, eine Art von Datensatz, eine Spalte oder die Beschreibung eines Werkzeugs in der Sprache des Lesers, unter den Schlüsseln `audit.actions.<aktion>`, `audit.kinds.<art>`, `audit.fields.<art>.<feld>` und `audit.mcp.<werkzeug>`. Ohne schreibt das Protokoll die Namen auf Englisch aus: aus `is_super_admin` wird `Is super admin`.

Zwei weitere Begriffe lassen einen Eintrag Schlüssel statt Wörter speichern, damit jeder Leser sie in seiner Sprache liest, und in den Wörtern von heute:

- `AuditTerm::Value { kind, field, value }`, für jeden Textwert einer Spalte und jeden Text einer Liste, etwa ein Recht `crm.contacts.view` oder einen Zustand `read_only`, unter `audit.values.<art>.<feld>.<wert>`. Ohne eigene Übersetzung erscheint ein Wert, wie er gespeichert ist, wie Namen auch; gleiche den Begriff ab, um die gespeicherten Schlüssel in Worten zu sagen:

  ```rust,no_run
  # use laravel_rust_audit::{AuditTerm, AuditViewer};
  # use laravel_rust_localization::trans;
  # impl AuditViewer for User { async fn may_read_audit(&self) -> laravel::Result<bool> { Ok(true) }
  fn translate(&self, term: AuditTerm<'_>) -> String {
      // `permission_label` steht für das Nachschlagen der Anwendung, das die Wörter eines Rechts zu seinem Namen findet.
      if let AuditTerm::Value { field: "permissions", value, .. } = term
          && let Some(label) = permission_label(value)
      {
          return trans(label);
      }
      // ...die Schlüssel oben, wie bisher.
  #     term.english()
  }
  # }
  # fn permission_label(name: &str) -> Option<&'static str> { (name == "audit.view").then_some("permissions.audit_view") }
  # mod laravel_rust_localization { pub fn trans(key: &str) -> String { key.to_owned() } }
  # #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
  # impl laravel_rust_audit::Auditable for User { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
  # fn main() {}
  ```

- `AuditTerm::Context(name)`, für die Namen dessen, was ein Eintrag neben seinen Änderungen über `with` festhält, unter `audit.context.<name>`; ohne Übersetzung ausgeschrieben, `batch_id` als `Batch id`.

Einen als Wert gespeicherten Zeitpunkt, etwa einen Ablauf, zeigen die Seiten wie den Zeitpunkt des Eintrags: in Sprache und Zeitzone des Lesers.

## 5. Was nur deine Anwendung weiß

`Auditable` für jedes beobachtete Model umsetzen: den Namen, den das Protokoll für einen Datensatz zeigt, und die Spalten, die es aufzeichnet.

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

Eine Spalte mit Werten braucht einen Typ, der sich serialisieren lässt; ein Geheimnis wie `PasswordHash` des Frameworks tut das nicht und kommt mit `masked` hinein. Das Protokoll nennt ein Model über seinen Morph-Namen (`#[model(morph = "...")]`, sonst der Name des Structs in snake_case) und seinen Schlüssel.

Wo die Seiten liegen und hinter welchem Präfix, entscheidet die Anwendung:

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

Unter dem gewählten Präfix liegen `/audit` (die Einträge, neueste zuerst, 50 je Seite) und `/audit/{audit_entry}` (ein Eintrag). Gäste schicken sie über `Authenticate` des Frameworks zur Anmeldung, allen, denen `may_read_audit` es verwehrt, antworten sie mit `404`. Wer JSON verlangt, bekommt JSON, mit oder ohne `ui`.

Die Liste lässt sich über die Abfrage eingrenzen: `subject=user:5` (ein Datensatz), `actor=user:5` oder `guest`, `console`, `schedule` bzw. `system` als `actor` (wer gehandelt hat), `action=updated`, `batch` (die Einträge einer Massenänderung, nach ihrer Kennung) sowie `from` und `to` (Tage, `to` eingeschlossen). Was sich nicht lesen lässt, bleibt weg und wird so angezeigt. Geblättert wird mit einem Cursor, `next_page_url` und `previous_page_url`, damit eine Seite beim millionsten Eintrag so schnell ist wie beim ersten.

## 6. Einschalten

Nach der Installation ist das Protokoll an. Der Feature-Flag `audit` schaltet es für die ganze Installation aus:

```sh
laravel audit:disable
laravel audit:enable
```

Aus eigenem Code tun `laravel_rust_audit::activate()`, `deactivate()` und `is_active()` dasselbe. **Aus wird nichts aufgezeichnet**: Die Seiten antworten `404`, `menu()` liefert nichts, die Werkzeuge sind weg, und kein Eintrag wird geschrieben. Die vorher geschriebenen Einträge bleiben und sind wieder da, sobald es an ist. Die Lücke selbst steht im Protokoll: Das Ausschalten schreibt `audit.switched` mit dem, der es tat, als letzten Eintrag vor der Lücke, das Einschalten als ersten danach. Schalte es nur darüber, nicht mit `feature::deactivate`, das die Lücke unbenannt ließe.

`laravel_rust_audit::menu::<User>().await?` liefert die Seite des Protokolls für dein Menü, mit Textschlüssel, Link und Flag; zeige sie dem, dem `may_read_audit` ja sagt.

## Eigene Einträge schreiben

Was keine Model-Änderung ist, schreibt die Anwendung selbst, mit einer angemeldeten Aktion:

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

`on` nimmt auch ein Model (`.on(&team)`). `changed` hält den alten und neuen Wert eines Felds fest, `masked` nur, dass es sich geändert hat; ein Feld, dessen Name nach einem Geheimnis aussieht (`password`, `token`, `api_key`, `recovery_codes`, …), wird von selbst maskiert. `with` fügt Zusammenhang hinzu. In den Werten von `changed` und `with` behält, in jeder Tiefe, ein Feld mit einem solchen Namen `[removed]` statt seines Werts. Eine nicht angemeldete Aktion zu schreiben schlägt fehl.

Welche Namen nach einem Geheimnis aussehen, ist die Liste, die alle Laravel-for-Rust-Pakete teilen. Die eigenen der Anwendung nennt `.secret_names(..)` am Provider: Teile von Namen, die hier auch Geheimnisse sind, und Namen, die nur so aussehen, etwa `password_reset` für ein Ja oder Nein:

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

Ein Schreiben per Abfrage löst kein Model-Ereignis aus, das Protokoll sieht es also nicht von selbst. Lass es stattdessen
über das Protokoll laufen: `delete_many` und `update_many` nehmen die Abfrage des Models, sperren die Zeilen, die sie
trifft, in der Reihenfolge ihrer Schlüssel, ändern genau diese und schreiben für jeden Datensatz einen Eintrag, alles in
einer Transaktion. Jeder Eintrag hält jede Spalte fest, die das Model nennt, wie bei einem einzelnen Datensatz, und die
Bedingung der Abfrage als SQL mit Platzhaltern unter `condition`, nie die Werte dazu. Alle Einträge einer solchen
Änderung gehören zu einer Massenänderung (`batch.id`, und `batch.records`, die Zahl der Datensätze, die sie geändert
hat, und damit ihrer Einträge; einem Leser, der einige davon nicht sieht, nur die, die er sieht), auf die die Seiten,
die Werkzeuge und `audit:list --batch` eingrenzen. Eine Änderung, die keinen Datensatz ändert, schreibt keinen Eintrag,
und wie viele Datensätze sie auch trifft: Sie braucht einige Anweisungen je 500 davon, nicht eine je Datensatz. Auf
MySQL und MariaDB können sich zwei solche Änderungen an denselben Zeilen verklemmen; die Datenbank beendet dann eine,
und die läuft von vorn, bis zu dreimal insgesamt.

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

`update_many` gibt seiner Closure eine Abfrage für bis zu 500 der gesperrten Datensätze auf einmal und schreibt einen
Eintrag für jeden Datensatz, dessen festgehaltene Spalten sich geändert haben. Eine maskierte Spalte lässt sich nicht
vergleichen: Nenne sie mit `.masked(User::password)`, wenn die Änderung sie setzt. Weil die Änderung noch einmal laufen
kann, ist die Closure ein `Fn`.

Für SQL, an dem das Protokoll keinen Teil hat, lies die Zeilen, die es zurückgibt, und schreibe sie auf:
`audit_deleted_many(&rows)` für gelöschte Zeilen, als eine Massenänderung mit einer Anweisung je 500;
`audit_deleted(&user)` und `audit_updated(&before, &after)` für eine einzelne Zeile, mit jeder Spalte, deren Wert sich
unterscheidet.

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

Das Lesen eines Datensatzes, das die Anwendung festhalten will, etwa ein Export oder ein Support-Blick in ein fremdes
Konto, ist ein Eintrag der eingebauten Aktion `read`: Er nennt, wer welchen Datensatz gelesen hat, nie, was darin steht.

```rust,no_run
# async fn example(customer: User) -> laravel::Result<()> {
laravel_rust_audit::audit_read(&customer).with("reason", "export").await?;
# Ok(()) }
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# impl laravel_rust_audit::Auditable for User { fn audit_label(&self) -> String { String::new() } fn audited() -> laravel_rust_audit::Audited<Self> { laravel_rust_audit::Audited::columns() } }
# fn main() {}
```

### Was andere Pakete ändern

Ein Paket mit eigenen Tabellen, etwa für Rollen oder API-Tokens, meldet seine Änderungen als Ereignisse:
laravel-rust-permissions in `events` (`RoleCreated`, `RolesChanged`, …), laravel-rust-api-tokens (`TokenIssued`,
`TokensRevoked`) und laravel-rust-mcp-access (`McpSettingsChanged`). Höre mit `#[listener(at_dispatch)]` darauf, damit
der Eintrag in der Transaktion des Pakets geschrieben und mit der Änderung behalten oder zurückgenommen wird, und schreibe
ihn mit `audit`; der Listener läuft dort, wo die Änderung gemacht wurde, also nennt der Eintrag, wer gehandelt hat, auch
über ein Token. Die Pakete hängen nicht vom Protokoll ab und das Protokoll nicht von ihnen.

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

## Wer gehandelt hat

| Wo | `Actor` |
| --- | --- |
| Eine Anfrage der Gruppe `web` | `Account`, das angemeldete Konto, oder `Guest` |
| Ein MCP-Werkzeug, über `mcp::attributed` | `Token`, Inhaber und Token |
| Eine Anfrage der Gruppe `api` | `Guest`, bis der Code hinter ihrem Guard `act_as` aufruft |
| Eine geplante Aufgabe | `Schedule`, mit dem Namen der Aufgabe |
| Ein Befehl, von Hand ausgeführt | `Console`, mit dem Befehl, wo er sich nennt |
| Ein Job aus der Warteschlange | wer ihn eingereiht hat |
| Der Server oder ein Worker von sich aus | `System` |

Das Framework verrät nicht, welcher Befehl läuft; ein Befehl, der seinen Namen im Protokoll haben will, sagt ihn, wie es `audit:enable` und `audit:disable` tun. Code, der einen Aufrufer anders anmeldet, etwa über ein API-Token außerhalb von MCP, nennt ihn genauso. Die Varianten mit Feldern entstehen über ihre Funktionen, weil sie Felder dazubekommen können:

```rust,no_run
use laravel_rust_audit::{Actor, act_as};

# fn example(user: User, token: laravel_rust_api_tokens::ApiToken) {
act_as(&Actor::console("users:import"));
act_as(&Actor::token("user", user.id, &user.name, token.id, &token.name));
# }
# #[laravel::model::model] #[derive(laravel::auth::Authenticatable)] struct User { id: i64, #[auth(username)] name: String, email: String, #[serde(skip)] password: laravel::hash::PasswordHash, #[serde(skip)] remember_token: Option<laravel::auth::RememberToken>, is_active: bool, is_super_admin: bool }
# fn main() {}
```

Kontoarten sind Morph-Namen von Models; `guest`, `console`, `schedule` und `system` sind vergeben. Ein Eintrag, der ein Konto einer solchen Art nennt oder einer, die nicht aus 1 bis 32 Kleinbuchstaben, Ziffern und `_` besteht, schlägt fehl.

## Datenschutz

Ein Änderungsprotokoll enthält personenbezogene Daten, also hält es so wenig fest wie möglich:

- **Nur genannte Spalten.** Eine Spalte wird nur aufgezeichnet, wenn ihr Model sie nennt; eine maskierte nur als geändert.
- **Keine Geheimnisse.** Werte unter Namen, die nach Geheimnissen aussehen, werden zu `[removed]`, in jeder Tiefe; eine Spalte mit solchem Namen muss maskiert sein. Lange Texte werden auf 1000 Zeichen gekürzt, Namen auf 255.
- **Keine Steuerzeichen.** Steuerzeichen und die Zeichen, die die Schreibrichtung umkehren, werden zu `�`: Ein Name kann weder das Terminal steuern, in das `audit:list` schreibt, noch auf den Seiten wie ein anderer aussehen. Die Seiten grenzen außerdem jeden Text aus einem Eintrag vom Text um ihn herum ab, damit selbst eine Zeile, die am Protokoll vorbei direkt in die Tabelle kam, die Wörter einer Seite nicht umdrehen kann.
- **Die Adresse, wenn gewünscht.** Ein Eintrag behält ID und Adresse der Anfrage, damit sich eine Änderung in den Logs einer Anfrage zuordnen lässt; `without_ip()` behält nur die ID. Die ID ist die, die das Framework der Anfrage gibt und die eine `X-Request-Id` des Clients übernimmt: Sie verbindet einen Eintrag mit Logs, beweist aber nicht, wer ihn geschickt hat.
- **Namen wie damals.** Ein Eintrag behält den Namen des Datensatzes und des Handelnden zum Zeitpunkt, damit er lesbar bleibt, wenn beide fort sind, bis der Eintrag am Ende seiner Frist gelöscht wird.
- **Eine Frist.** 365 Tage, wenn nichts anderes festgelegt ist; `audit:prune` löscht ältere Einträge täglich. Ein Eintrag wird als Ganzes gelöscht, mit Adresse und Namen.

Die Datenschutzerklärung sollte sagen, was das Protokoll aufbewahrt, wie lange und wozu.

## Gegen Manipulation

Das Protokoll schreibt Einträge und löscht alte; es ändert nie einen. Gebt dem Datenbanknutzer der Anwendung `INSERT`, `SELECT` und `DELETE` auf `audit_entries` und kein `UPDATE`, dann kann nicht einmal die Anwendung einen Eintrag nachträglich ändern. Wer die Rechte der Datenbank selbst hat, kann es weiterhin; ein Protokoll, das beweist, dass niemand es angefasst hat, braucht einen Speicher außerhalb der Datenbank.

## Seiten

Mit dem Feature `ui` kommen die Seiten mit dem Crate. Nach der Installation und nach jedem Update `laravel audit:ui` ausführen: Es schreibt sie nach `resources/js/pages/vendor/audit` und `resources/js/vendor/audit`, ersetzt, was eine frühere Version geschrieben hat, und Vite baut sie mit den eigenen Seiten. Die Dateien einchecken.

Die Seiten lesen ihre Props aus `@/wayfinder/pages`, das `laravel wayfinder:generate` aus den Rust-Typen des Pakets schreibt; ihre Namen beginnen mit `Audit`. `WayfinderServiceProvider` registrieren und nach `laravel audit:ui` `laravel wayfinder:generate` ausführen, wie für die eigenen Seiten.

Die Seiten zeichnen ihre Liste mit der Tabelle der Anwendung. Sie wird ihnen einmal übergeben, um jede Seite:

```tsx
import { AuditUi } from '@/vendor/audit/ui';

<AuditUi DataTable={DataTable}>{page}</AuditUi>;
```

Die Tabelle bekommt die Spalten, Zeilen, `query` und Filter (`select` und `date`), die die Seiten ihr geben; die Links zur Seite davor und danach zeichnen die Seiten selbst, weil ein Cursor keine Seitenzahlen kennt.

Der Befehl ersetzt und entfernt nur Dateien, die mit seiner Zeile `// Generated by laravel-rust-audit …` beginnen. Eine eigene Datei, wo eine Seite hingehört, oder ein symbolischer Link auf dem Weg hält ihn an, bevor er etwas schreibt, mit einer Meldung, die den Pfad nennt. Die Texte der Seiten gibt es auf Deutsch und Englisch (`vendor/audit/i18n`); jeder Text lässt sich unter demselben Schlüssel in den Übersetzungen überschreiben, die die Seiten teilen. Einen Wert zeigen sie in den Worten des Lesers: einen Schalter als an oder aus (`audit.values.on`, `audit.values.off`), eine Liste von Texten oder Zahlen mit Kommas getrennt, eine leere als `audit.values.empty`.

## MCP

Mit `mcp` liefert `laravel_rust_audit::mcp::tools(area)` die Werkzeuge des Protokolls für einen Bereich der [`laravel-rust-mcp-access`](https://crates.io/crates/laravel-rust-mcp-access)-Einrichtung: `audit_entries_list` und `audit_entry_show`. Beide lesen nur. Legt sie in einen Bereich, den nur erreicht, wer das Protokoll lesen darf, damit niemand sonst sie aufgelistet sieht.

Jedes Werkzeug der Anwendung geht durch `mcp::attributed`, damit, was ein Werkzeug ändert, als Änderung des Token-Inhabers mit dem Token festgehalten wird statt als die eines Gasts:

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

Der Token-Inhaber nennt über `AuditHolder` die Person hinter einem Token und was ein Token ihr über das hinaus vorenthält, was sie ohnehin nicht sieht. Ein Inhaber, der keine Person ist, etwa ein Dienstkonto, findet nichts:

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

Jedes Werkzeug fragt `may_read_audit`, bevor es seine Argumente liest, und antwortet allen, die nicht lesen dürfen, mit „nicht gefunden“. Es lässt die Einträge weg, die die Person auf den Seiten nicht sieht (`hidden_in_audit`), die kein Token zeigen kann, und dazu die über das, was `hidden_through` für das Token nennt, mit dem es aufgerufen wird: Ein Token, das weniger darf als sein Inhaber, etwa ein Alltags-Token ohne den Bereich der Verwaltung, sieht weniger als die Person. `hidden_through` hat keinen Standard, damit jede Anwendung entscheidet, was ihre Tokens sehen. Ein Token, das eine ganze Art von Datensätzen nicht erreicht, etwa die Rollen eines Bereichs, den es nicht hat, nennt die Art in `hidden_kinds_through` statt jedes ihrer Datensätze in `hidden_through`: Die Werkzeuge lassen jeden Eintrag über einen Datensatz dieser Art und jeden, den ein Konto dieser Art gemacht hat, weg, gleich teuer, wie viele es auch sind. `Kind::of::<Role>()` ist die Art eines Models nach seinem Morph-Namen, die der Compiler prüft; `Kind::named` ist für eine Art, die kein Model ist, wie bei `Subject::named`; eine Art, die keine sein kann, etwa `Module`, lässt das Werkzeug scheitern, statt nichts zu verbergen. Ohne die Methode hält ein Token keine Art zurück. `audit_entries_list` nimmt die Filter der Seite und antwortet mit `entries`, `next` (der `cursor` der nächsten Seite), `query` und `actions`; `audit_entry_show` nimmt eine `id`. Die Beschreibungen der Werkzeuge sind `AuditTerm::Tool`-Begriffe, die `AuditHolder::describe` übersetzt, ohne Weiteres über `translate` der Person; wer es überschreibt, beschreibt sie auch einem Dienstkonto in seiner Sprache.

## Die Routen

| Methode | Pfad | Mit `ui` | Als JSON |
| --- | --- | --- | --- |
| GET | `/audit` | die Einträge, neueste zuerst | die Einträge mit Filtern und Cursor |
| GET | `/audit/{audit_entry}` | ein Eintrag mit seinen Änderungen | der Eintrag |

`routes` hängt beide ein. Wer JSON verlangt (`Accept: application/json`), bekommt immer JSON.

## Konsole

| Befehl | Was er tut |
| --- | --- |
| `audit:list` | Listet die neuesten Einträge; `--subject`, `--actor`, `--action`, `--batch` und `--limit` (25) grenzen ein. |
| `audit:enable`, `audit:disable` | Schaltet das Protokoll für die ganze Installation an oder aus: Aus wird nichts aufgezeichnet, und Seiten und Werkzeuge sind weg. |
| `audit:prune` | Löscht Einträge, die älter sind als die Frist, in Stapeln. Das Paket plant ihn täglich ein. |
| `audit:ui` | Schreibt die Seiten nach `resources/js` (mit `ui`). |

## Ohne Inertia

Das Feature `ui` weglassen: Dieselben Routen antworten JSON für eigene Seiten (siehe [Die Routen](#die-routen)), und `laravel_rust_audit::list` und `find` liefern die Einträge als Typen, jede fragt zuerst `may_read_audit` und `hidden_in_audit`. Mit `typescript` gibt es ihre Typen auch als TypeScript.

## Aktualisieren

Nach `cargo update` mit `ui` `laravel audit:ui` ausführen, damit die Seiten in `resources/js` zur neuen Version passen; `assert_ui_current` schlägt fehl, bis das geschehen ist. Eine neue Minor-Version sagt unter „Upgrading“ in CHANGELOG.md, was zu ändern ist.

### Von 0.9 auf 0.10

Diese Abhängigkeit auf `0.10` heben, mit `mcp` zusammen mit `laravel-rust-mcp-access` 0.10 und jedem anderen Paket der
Anwendung, das darauf läuft. Mit `mcp` ergänzt der `AuditHolder` `hidden_through`: was die Werkzeuge des Protokolls für
ein Token über `hidden_in_audit` hinaus weglassen, das sie selbst weglassen. Der veraltete Zweitname von `Subject::labeled` ist entfernt: `labeled` aufrufen. CHANGELOG.md nennt jeden Schritt.

### Von 0.8 auf 0.9

Diese Abhängigkeit auf `0.9` heben, mit `mcp` zusammen mit `laravel-rust-mcp-access` 0.9 und jedem anderen Paket der
Anwendung, das darauf läuft. Eine Anwendung, die einige Konten vor den anderen verbirgt, ergänzt ihren `AuditViewer` um
`hidden_in_audit`; bis dahin sieht ein Leser die Einträge über sie, wie bisher. Ein Datensatz heißt jetzt `labeled`, in
US-Schreibung; der alte Name geht weiter, als veraltet markiert. `MenuItem` entsteht mit `MenuItem::new`. CHANGELOG.md
nennt jeden Schritt.

### Von 0.7 auf 0.8

Hebe diese Abhängigkeit auf `0.8`, mit `mcp` zusammen mit `laravel-rust-mcp-access` 0.8 und jedem anderen Paket der
Anwendung, das darauf läuft (laravel-rust-authentication 0.14 und laravel-rust-monitor 0.8). Am Protokoll und seinen
Seiten ändert sich sonst nichts; was sich am Endpunkt ändert, sagt laravel-rust-mcp-access 0.8 in
seinen eigenen Hinweisen.

### Von 0.6 auf 0.7

Hebe diese Abhängigkeit auf `0.7`, mit `mcp` zusammen mit `laravel-rust-mcp-access` 0.7 und jedem anderen Paket der
Anwendung, das darauf läuft (laravel-rust-authentication 0.13 und laravel-rust-monitor 0.7), und führe mit `ui` `laravel
audit:ui` aus. Am Protokoll ändert sich sonst nichts; was sich am Endpunkt ändert, sagt laravel-rust-mcp-access 0.7 in
seinen eigenen Hinweisen.

### Von 0.5 auf 0.6

Mit `ui` braucht die Anwendung [`laravel-rust-wayfinder`](https://crates.io/crates/laravel-rust-wayfinder) 0.3 mit
seinem `WayfinderServiceProvider`: Die Seiten lesen ihre Props aus `@/wayfinder/pages`. `laravel audit:ui` ausführen,
dann `laravel wayfinder:generate`. Mit `mcp` im selben Schritt `laravel-rust-mcp-access` auf 0.6 heben.

### Von 0.4 auf 0.5

`laravel migrate` ausführen: Zwei Migrationen ergänzen `audit_entries` um die Spalten der Massenänderung und ihren Index.
Der Index entsteht außerhalb einer Transaktion, damit PostgreSQL währenddessen weiter Einträge annimmt; schlägt das
fehl, den Index `audit_entries_batch_id_id_index` löschen und erneut migrieren. `AuditFilter` hat ein Feld mehr,
`batch`: einen Filter mit `..AuditFilter::default()` bauen. Mit `ui` `laravel audit:ui` ausführen. Eine Anwendung, die
die Namen des Zusammenhangs übersetzt, ergänzt `audit.context.condition` in jeder Sprache.

### Von 0.3 auf 0.4

Zuerst die Anwendung auf laravel-rust 0.3 heben, wie dessen `docs/upgrade.md` es beschreibt, und diese Abhängigkeit im
selben Schritt auf `0.4`. Das Protokoll hat eine eingebaute Aktion mehr, `read`: Eine Anwendung, die die Aktionen
übersetzt, ergänzt `audit.actions.read` in jeder Sprache.

## Grenzen

- **Änderungen ohne Model-Ereignisse werden nicht von selbst aufgezeichnet.** Ein Massen-`update!` oder `delete` auf eine Abfrage, `insert`, `upsert`, ein Schreiben in `model::without_events` oder mit `.quietly()` löst kein Ereignis aus, also sieht das Protokoll nichts. Änderungen per Abfrage über `delete_many` und `update_many` laufen lassen, die übrigen selbst mit `audit`, `audit_updated`, `audit_deleted` oder `audit_deleted_many` schreiben.
- **Ein Model auf einer eigenen Verbindung.** `delete_many` und `update_many` sperren und ändern seine Zeilen in einer Transaktion auf dieser Verbindung. Die Einträge gehen an die Verbindung des Protokolls, in einer eigenen Transaktion, als letzter Schritt der Änderung, bevor sie bestätigt wird: Ein fehlgeschlagenes Schreiben macht die Änderung rückgängig, aber beide werden nicht als eins bestätigt, und scheitert danach die Bestätigung der Änderung, bleiben ihre Einträge.
- **Sperren, keine Bedingungen.** `delete_many` und `update_many` sperren die Zeilen, die eine Abfrage trifft; eine währenddessen eingefügte Zeile, die passen würde, bleibt unverändert. Die Zeilen bleiben gesperrt, bis die ganze Änderung geschrieben ist, und ihre Schlüssel und Einträge bleiben bis dahin im Speicher: Teile die Abfrage bei vielen Tausend Datensätzen. Postgres sortiert die Zeilen, bevor es sie sperrt, also warten zwei Änderungen an denselben Zeilen aufeinander. MySQL und MariaDB sperren in der Reihenfolge des Index, den die Bedingung liest, also können sich zwei davon verklemmen; die, die die Datenbank beendet, läuft von vorn, bis zu dreimal insgesamt, und schlägt danach fehl. SQLite hat keine Zeilensperren: Dort schlägt eine Transaktion fehl, wenn sie schreibt, nachdem eine andere Verbindung ihre Zeilen geändert hat.
- **Nur eine Transaktion macht es atomar.** In `db::transaction` bleibt ein Eintrag mit seiner Änderung oder wird mit ihr zurückgerollt. Außerhalb speichert das Framework die Änderung, bevor der Eintrag geschrieben wird; schlägt das Schreiben des Eintrags fehl, bleibt die Änderung ohne ihn, und der Aufrufer bekommt trotzdem den Fehler. Änderungen, die nachweisbar sein müssen, in eine Transaktion legen.
- **Nur, was geschehen ist.** Abgelehnte Versuche werden nicht geschrieben; die stehen in den Logs des Frameworks und der Anwendung.
- **Verborgene Konten werden über ihre Einträge verborgen, nicht über ihren Namen.** `hidden_in_audit` lässt die Einträge über ein verborgenes Konto und die, die es gemacht hat, weg. Ein Eintrag über etwas anderes, der eines in seiner Bezeichnung, seinen Änderungen oder seinem Kontext nennt, bleibt.
- **Anmelden und Handeln in einer Anfrage.** Das Konto wird zu Beginn der Anfrage festgehalten; was eine Anfrage direkt nach dem Anmelden tut, zählt als das eines Gasts.
- **Andere Zugänge nennen ihren Aufrufer selbst.** In der Gruppe `api` außerhalb von MCP kennt das Protokoll den Aufrufer eines Tokens erst, wenn der Code hinter dem Guard `act_as` aufruft; bis dahin nennt ein Eintrag einen Gast. Ein Befehl nennt sich genauso.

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
