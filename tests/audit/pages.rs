//! The log's routes: only for those who may read it, as JSON and as pages, and `laravel audit:ui`.

use laravel::db;
use laravel::model::update;
use laravel::testing::prelude::*;

use crate::common::{self, User};

/// The TypeScript the pages read their props from, as `wayfinder:generate` writes it into an application: checked in
/// at `resources/js/wayfinder`, so the pages are type-checked here. `AUDIT_BLESS=1` writes it anew.
#[cfg(feature = "ui")]
#[laravel::test(app = common::create)]
async fn the_types_of_the_pages_are_current(app: Application) -> laravel::Result<()> {
    let command = if std::env::var_os("AUDIT_BLESS").is_some() {
        "wayfinder:generate"
    } else {
        "wayfinder:generate --check"
    };

    app.command(command).await.assert_successful();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_guest_is_turned_away(app: Application) -> laravel::Result<()> {
    User::member().await?;
    let entry: i64 = db::table("audit_entries").value("id").await?.unwrap_or_default();

    // The test application has no login page to send a guest to.
    app.get("/admin/audit").await.assert_unauthorized();
    app.get("/admin/audit")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.get(format!("/admin/audit/{entry}")).await.assert_unauthorized();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn someone_who_may_not_read_finds_nothing(app: Application) -> laravel::Result<()> {
    let bob = User::member().await?;
    let entry: i64 = db::table("audit_entries").value("id").await?.unwrap_or_default();

    app.get("/admin/audit").acting_as(&bob).await.assert_not_found();
    app.get(format!("/admin/audit/{entry}"))
        .acting_as(&bob)
        .await
        .assert_not_found();
    // Input that would be refused tells no more: the right comes first.
    app.get("/admin/audit?from=yesterday")
        .acting_as(&bob)
        .await
        .assert_not_found();
    app.get("/admin/audit/x").acting_as(&bob).await.assert_not_found();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_entries_are_answered_as_json_newest_first(app: Application) -> laravel::Result<()> {
    let mut ada = User::admin().await?;
    update!(ada { name: "Ada Lovelace" }).await?;

    let response = app
        .get("/admin/audit")
        .acting_as(&ada)
        .header("accept", "application/json")
        .await;
    response.assert_ok();
    let page = response.json();
    assert_eq!(page["data"][0]["action"], json!("updated"));
    assert_eq!(
        page["data"][0]["subject"],
        json!({ "kind": "user", "key": ada.id.to_string(), "label": "Ada Lovelace" })
    );
    assert_eq!(page["data"][0]["actor"], json!({ "type": "console", "command": null }));
    assert_eq!(page["data"][1]["action"], json!("created"));

    let id = page["data"][1]["id"].as_i64().unwrap_or_default();
    let shown = app
        .get(format!("/admin/audit/{id}"))
        .acting_as(&ada)
        .header("accept", "application/json")
        .await;
    shown.assert_ok();
    assert_eq!(shown.json()["changes"][0], json!({ "field": "name", "new": "Ada" }));

    app.get("/admin/audit/999999")
        .acting_as(&ada)
        .header("accept", "application/json")
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn entries_about_or_by_a_hidden_account_are_not_there_for_the_others(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;
    let hal = User::hidden_admin().await?;
    User::member().await?;
    app.post("/modules").acting_as(&hal).await.assert_no_content();
    let by_hal: i64 = db::table("audit_entries")
        .filter(db::col("actor_id").eq(hal.id))
        .value("id")
        .await?
        .unwrap_or_default();

    let listed = |viewer: &User| {
        let request = app
            .get("/admin/audit")
            .acting_as(viewer)
            .header("accept", "application/json");
        async move {
            let page = request.await.assert_ok().json();
            page["data"].as_array().map_or_default(|entries| {
                entries
                    .iter()
                    .map(|entry| entry["subject"]["label"].as_str().unwrap_or_default().to_owned())
                    .collect::<Vec<_>>()
            })
        }
    };
    assert_eq!(listed(&ada).await, ["Bob", "Ada"]);
    assert_eq!(listed(&hal).await, ["CRM", "Bob", "Hal", "Ada"]);
    app.get(format!("/admin/audit/{by_hal}"))
        .acting_as(&ada)
        .header("accept", "application/json")
        .await
        .assert_not_found();
    app.get(format!("/admin/audit/{by_hal}"))
        .acting_as(&hal)
        .header("accept", "application/json")
        .await
        .assert_ok();

    Ok(())
}

// No action, kind or key holds a control character, and the database refuses a NUL: such a filter is left out as one
// that doesn't parse, rather than ending in an error.
#[laravel::test(app = common::create)]
async fn a_filter_with_a_control_character_is_left_out(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;

    for filter in [
        "action=crea%00ted",
        "action=crea%07ted",
        "subject=us%00er:1",
        "subject=user:1%00x",
        "actor=us%00er:1",
        "actor=con%00sole",
        "batch=0b6c%00x",
    ] {
        let response = app
            .get(format!("/admin/audit?{filter}"))
            .acting_as(&ada)
            .header("accept", "application/json")
            .await;
        response.assert_ok();
        assert_eq!(response.json()["data"].as_array().map(Vec::len), Some(1), "{filter}");
    }

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_entries_page_with_a_cursor(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;
    for _ in 0..laravel_rust_audit::PER_PAGE {
        let mut ada = ada.clone();
        update!(ada {
            is_admin: true,
            name: laravel::str::random(8)
        })
        .await?;
    }

    let first = app
        .get("/admin/audit")
        .acting_as(&ada)
        .header("accept", "application/json")
        .await;
    let first = first.json();
    assert_eq!(first["data"].as_array().map(Vec::len), Some(50));
    let next = first["next_page_url"].as_str().unwrap_or_default().to_owned();
    assert!(next.contains("cursor="), "{next}");

    let (_, path) = next.split_once("/admin").expect("the link leads to the log");
    let path = format!("/admin{path}");
    let second = app
        .get(&path)
        .acting_as(&ada)
        .header("accept", "application/json")
        .await;
    let second = second.json();
    assert_eq!(second["data"].as_array().map(Vec::len), Some(1));
    assert_eq!(second["data"][0]["action"], json!("created"));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn switched_off_the_log_is_gone_records_nothing_and_notes_the_gap(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;
    laravel_rust_audit::deactivate().await?;

    app.get("/admin/audit").acting_as(&ada).await.assert_not_found();
    assert_eq!(laravel_rust_audit::menu::<User>().await?, Vec::new());
    User::member().await?;
    let actions: Vec<String> = db::table("audit_entries").order_by("id").pluck("action").await?;
    assert_eq!(actions, ["created", "audit.switched"]);

    laravel_rust_audit::activate().await?;
    User::member().await?;
    let actions: Vec<String> = db::table("audit_entries").order_by("id").pluck("action").await?;
    assert_eq!(actions, ["created", "audit.switched", "audit.switched", "created"]);
    app.get("/admin/audit").acting_as(&ada).await.assert_ok();
    let [item] = laravel_rust_audit::menu::<User>().await?.try_into().expect("one page");
    assert_eq!((item.label, item.flag), ("audit.title", "audit"));
    assert!(item.href.ends_with("/admin/audit"), "{}", item.href);

    Ok(())
}

#[cfg(feature = "ui")]
mod ui {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::Ordering;

    use laravel_rust_audit::assert_ui_current;

    use laravel_rust_audit::{Action, Subject, audit};

    use super::*;
    use crate::common::counting_queries;

    #[laravel::test(app = common::create)]
    async fn the_page_shows_the_entries_in_words_with_their_filters(app: Application) -> laravel::Result<()> {
        let mut ada = User::admin().await?;
        update!(ada { is_admin: false }).await?;
        update!(ada { is_admin: true }).await?;

        let queries = counting_queries();
        app.get(format!(
            "/admin/audit?subject=user:{}&action=updated&from=nonsense",
            ada.id
        ))
        .acting_as(&ada)
        .await
        .assert_inertia()
        .component("vendor/audit/Index")
        .has_count("entries", 2)
        .equals("entries.0.action_label", "Updated")
        .equals("entries.0.subject.kind_label", "User")
        .equals("entries.0.subject.reference", format!("user:{}", ada.id))
        .equals("entries.0.changes.0.label", "Is admin")
        .equals("entries.0.actor_reference", serde_json::Value::Null)
        .satisfies("entries.0.href", |href: String| href.contains("/admin/audit/"))
        .equals("query.subject", format!("user:{}", ada.id))
        .equals("query.action", "updated")
        .equals("query.from", serde_json::Value::Null)
        .equals("pages.next", serde_json::Value::Null)
        .equals("actions.0.value", "audit.switched")
        .satisfies("index", |index: String| index.ends_with("/admin/audit"));
        // The session's user, the right, the switch, the entries and the cursor's look ahead: none per entry.
        let counted = queries.load(Ordering::SeqCst);
        assert!(counted <= 6, "{counted} queries");

        Ok(())
    }

    #[laravel::test(app = common::create)]
    async fn an_entry_shows_its_columns_before_and_after(app: Application) -> laravel::Result<()> {
        let mut ada = User::admin().await?;
        update!(ada { name: "Ada Lovelace" }).await?;
        let id: i64 = db::table("audit_entries")
            .filter(db::col("action").eq("updated"))
            .value("id")
            .await?
            .unwrap_or_default();

        app.get(format!("/admin/audit/{id}"))
            .acting_as(&ada)
            .await
            .assert_inertia()
            .component("vendor/audit/Show")
            .equals("entry.id", id)
            .equals("entry.changes.0.field", "name")
            .equals("entry.changes.0.label", "Name")
            .equals("entry.changes.0.old", "Ada")
            .equals("entry.changes.0.new", "Ada Lovelace")
            .equals("entry.actor", json!({ "type": "console", "command": null }))
            .satisfies("index", |index: String| index.ends_with("/admin/audit"));

        Ok(())
    }

    #[laravel::test(app = common::create)]
    async fn the_page_narrows_to_one_change_of_many_records(app: Application) -> laravel::Result<()> {
        let ada = User::admin().await?;
        User::member().await?;
        laravel_rust_audit::delete_many(User::query().filter(User::is_admin.eq(false)))
            .with("reason", "inactive")
            .await?;
        let batch: String = db::table("audit_entries")
            .filter(db::col("batch_id").is_not_null())
            .value("batch_id")
            .await?
            .unwrap_or_default();

        let queries = counting_queries();
        app.get(format!("/admin/audit?batch={batch}"))
            .acting_as(&ada)
            .await
            .assert_inertia()
            .component("vendor/audit/Index")
            .has_count("entries", 1)
            .equals("entries.0.action", "deleted")
            .equals("entries.0.subject.label", "Bob")
            .equals("entries.0.batch", json!({ "id": batch, "records": 1 }))
            .equals("entries.0.context.reason", "inactive")
            .equals("entries.0.context_labels.condition", "Condition")
            .equals("query.batch", batch.as_str());
        let counted = queries.load(Ordering::SeqCst);
        assert!(counted <= 6, "{counted} queries");

        Ok(())
    }

    #[laravel::test(app = common::create)]
    async fn values_and_the_context_are_shown_in_the_readers_words(app: Application) -> laravel::Result<()> {
        let ada = User::admin().await?;
        audit(Action::UPDATED)
            .on(Subject::of(&ada))
            .changed("state", "on", "read_only")
            .changed("areas", vec!["crm"], vec!["crm", "read_only"])
            .changed("is_admin", false, true)
            .with("batch_id", 7)
            .with("reason", "trial")
            .await?;
        let ids: Vec<i64> = db::table("audit_entries").order_by("id").pluck("id").await?;
        let id = ids.last().copied().unwrap_or_default();

        app.get(format!("/admin/audit/{id}"))
            .acting_as(&ada)
            .await
            .assert_inertia()
            .equals("entry.changes.0.old", "on")
            .equals("entry.changes.0.new", "Read only")
            .equals("entry.changes.1.new", json!(["crm", "Read only"]))
            .equals("entry.changes.2.new", true)
            .equals("entry.context.batch_id", 7)
            .equals("entry.context_labels.batch_id", "Batch")
            .equals("entry.context_labels.reason", "Reason");
        // ...while the entry keeps the keys, to say them in another reader's words.
        let stored: Vec<db::Json<serde_json::Value>> = db::table("audit_entries")
            .filter(db::col("id").eq(id))
            .pluck("changes")
            .await?;
        let stored: String = stored.iter().map(|changes| changes.0.to_string()).collect();
        assert!(
            stored.contains("read_only") && !stored.contains("Read only"),
            "{stored}"
        );

        Ok(())
    }

    /// The shadcn/ui components the pages use, as an application that has them keeps them.
    const SHADCN: [&str; 2] = ["badge", "button"];

    fn base_path(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name)
    }

    /// An application in a folder of its own, emptied at the start of each run.
    fn in_folder(name: &str) -> Application {
        let _ = fs::remove_dir_all(base_path(name));
        common::configure()
            .with_envs([("APP_BASE_PATH", base_path(name).to_string_lossy().into_owned())])
            .create()
    }

    fn with_shadcn() -> Application {
        in_folder("audit-ui")
    }

    fn without_badge() -> Application {
        in_folder("audit-ui-without-badge")
    }

    fn shadcn_components(js: &Path, names: &[&str]) -> std::io::Result<()> {
        fs::create_dir_all(js.join("components/ui"))?;
        for name in names {
            fs::write(js.join(format!("components/ui/{name}.tsx")), "export {};")?;
        }
        Ok(())
    }

    #[laravel::test(app = with_shadcn)]
    async fn the_command_writes_the_pages_into_the_application(app: Application) -> laravel::Result<()> {
        let js = base_path("audit-ui").join("resources/js");
        shadcn_components(&js, &SHADCN)?;
        fs::write(js.join("app.tsx"), "// the application's own")?;

        app.command("audit:ui").await.assert_successful();

        assert_eq!(fs::read_to_string(js.join("app.tsx"))?, "// the application's own");
        let page = fs::read_to_string(js.join("pages/vendor/audit/Index.tsx"))?;
        assert!(page.starts_with("// Generated by laravel-rust-audit "), "{page}");
        assert_ui_current(&js);

        fs::write(js.join("vendor/audit/i18n.ts"), "// changed by hand")?;
        let outdated = std::panic::catch_unwind(|| assert_ui_current(&js)).unwrap_err();
        let message = outdated.downcast_ref::<String>().cloned().unwrap_or_default();
        assert!(message.contains("vendor/audit/i18n.ts"), "{message}");
        assert!(message.ends_with("Run `laravel audit:ui`."), "{message}");

        Ok(())
    }

    #[laravel::test(app = without_badge)]
    async fn the_command_names_the_missing_shadcn_components_and_writes_nothing(
        app: Application,
    ) -> laravel::Result<()> {
        let js = base_path("audit-ui-without-badge").join("resources/js");
        shadcn_components(&js, &["button"])?;

        app.command("audit:ui")
            .await
            .assert_failed()
            .assert_error_output_contains("`npx shadcn@latest add badge`");

        assert!(!js.join("pages/vendor/audit").exists());

        Ok(())
    }
}
