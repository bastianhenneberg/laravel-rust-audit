//! What the log records: every watched write with its actor, in the same transaction, and nothing else.

use laravel::db;
use laravel::model::{self, create, update};
use laravel::testing::prelude::*;
use laravel_rust_audit::{
    Actor, AuditFilter, SecretNames, Subject, act_as, audit, audit_deleted, audit_read, audit_updated,
};
use serde_json::Value;

use crate::common::{self, MODULE_SWITCHED, User, written};

/// The one entry of `action`, as the pages and the JSON answer show it.
async fn entry(admin: &User, action: &str) -> laravel::Result<laravel_rust_audit::AuditEntry> {
    let filter = AuditFilter {
        action: Some(action.to_owned()),
        ..AuditFilter::default()
    };
    let found = laravel_rust_audit::list(admin, &filter).await?;
    let mut entries = found.into_items();
    assert_eq!(entries.len(), 1, "{action}");
    Ok(entries.remove(0))
}

fn changes(entry: &laravel_rust_audit::AuditEntry) -> Value {
    serde_json::to_value(&entry.changes).unwrap_or_default()
}

#[laravel::test(app = common::create)]
async fn creating_updating_and_deleting_a_model_writes_an_entry_each(_app: Application) -> laravel::Result<()> {
    let mut ada = User::admin().await?;
    update!(ada {
        name: "Ada Lovelace",
        is_admin: false
    })
    .await?;
    let id = ada.id;
    update!(ada { is_admin: true }).await?;
    ada.clone().delete().await?;
    let admin = User::admin().await?;

    let user = format!("user:{id}");
    assert_eq!(
        written().await?[..4],
        [
            ("created".to_owned(), user.clone()),
            ("updated".to_owned(), user.clone()),
            ("updated".to_owned(), user.clone()),
            ("deleted".to_owned(), user.clone()),
        ]
    );

    let created = &laravel_rust_audit::list(&admin, &AuditFilter::default())
        .await?
        .into_items()[4];
    assert_eq!(created.subject.label, "Ada");
    assert_eq!(
        changes(created),
        json!([
            { "field": "name", "new": "Ada" },
            { "field": "email", "new": "ada@example.com" },
            { "field": "is_admin", "new": true },
            { "field": "password", "masked": true },
        ])
    );
    let filter = AuditFilter {
        subject: Some(user),
        action: Some("updated".to_owned()),
        ..AuditFilter::default()
    };
    let updated = laravel_rust_audit::list(&admin, &filter).await?.into_items();
    assert_eq!(
        changes(&updated[1]),
        json!([
            { "field": "name", "old": "Ada", "new": "Ada Lovelace" },
            { "field": "is_admin", "old": true, "new": false },
        ])
    );
    // The entry keeps the name the record had then.
    assert_eq!(updated[1].subject.label, "Ada Lovelace");
    let deleted = entry(&admin, "deleted").await?;
    assert_eq!(deleted.subject.label, "Ada Lovelace");
    assert_eq!(changes(&deleted)[0], json!({ "field": "name", "old": "Ada Lovelace" }));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_column_the_model_doesnt_name_stays_out_of_the_log(_app: Application) -> laravel::Result<()> {
    let mut bob = User::member().await?;
    update!(bob {
        note: Some("private".to_owned())
    })
    .await?;
    update!(bob { password: "changed" }).await?;

    let entries = written().await?;
    assert_eq!(entries.len(), 2, "{entries:?}");
    let admin = User::admin().await?;
    assert_eq!(
        changes(&entry(&admin, "updated").await?),
        json!([{ "field": "password", "masked": true }])
    );
    let stored: Vec<db::Json<Value>> = db::table("audit_entries").pluck("changes").await?;
    let stored = stored.iter().map(|changes| changes.0.to_string()).collect::<String>();
    assert!(!stored.contains("private") && !stored.contains("changed"), "{stored}");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn an_entry_is_rolled_back_with_its_change(_app: Application) -> laravel::Result<()> {
    let failed: laravel::Result<()> = db::transaction(async |_| {
        User::member().await?;
        Err(laravel::abort_with(500, "the request fails after the write"))
    })
    .await;
    assert!(failed.is_err());

    assert_eq!(User::query().count().await?, 0);
    assert_eq!(written().await?, []);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_change_inside_a_transaction_goes_when_its_entry_fails(_app: Application) -> laravel::Result<()> {
    // `system` names nobody, so no entry may name an account of that kind, and writing it fails.
    act_as(&Actor::account("system", 1, "Impostor"));

    let failed: laravel::Result<User> = db::transaction(async |_| User::member().await).await;

    let error = failed.expect_err("the entry fails");
    assert!(error.to_string().contains("actor kind `system`"), "{error}");
    assert_eq!(User::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn outside_a_transaction_a_change_stays_when_its_entry_fails(_app: Application) -> laravel::Result<()> {
    act_as(&Actor::token("x".repeat(33), 1, "Impostor", 7, "Laptop"));

    let _failed: laravel::Error = User::member().await.expect_err("the entry fails");

    // The framework saves the row before the entry is written; only a transaction takes both back.
    assert_eq!(User::query().count().await?, 1);
    assert_eq!(written().await?, []);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_job_acts_as_whoever_dispatched_it(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;

    app.post("/rename-later").acting_as(&ada).await.assert_status(202);

    let renamed = entry(&ada, "updated").await?;
    assert_eq!(renamed.subject.label, "Ada Byron");
    assert_eq!(renamed.actor, Actor::account("user", ada.id, "Ada"));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_scheduled_task_is_named_with_the_task(app: Application) -> laravel::Result<()> {
    User::member().await?;

    app.command("schedule:run").await.assert_successful();

    let admin = User::query().filter(User::is_admin.eq(true)).first().await?.unwrap();
    let promoted = entry(&admin, "updated").await?;
    assert!(
        matches!(&promoted.actor, Actor::Schedule { task, .. } if task == "audit_tests.promote"),
        "{:?}",
        promoted.actor
    );
    let by_schedule = AuditFilter {
        actor: Some("schedule".to_owned()),
        ..AuditFilter::default()
    };
    assert_eq!(
        laravel_rust_audit::list(&admin, &by_schedule).await?.into_items().len(),
        1
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn writes_without_model_events_are_not_recorded(_app: Application) -> laravel::Result<()> {
    let bob = User::member().await?;
    update!(User::query().filter(User::id.eq(bob.id)) { name: "Robert" }).await?;
    let mut found = User::query().find(bob.id).await?.unwrap();
    model::without_events(async { update!(found { name: "Bobby" }).await }).await?;

    assert_eq!(written().await?.len(), 1);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn writes_by_query_are_recorded_with_every_column_the_model_names(_app: Application) -> laravel::Result<()> {
    let bob = User::member().await?;
    let mut renamed = bob.clone();
    renamed.name = "Robert".to_owned();
    renamed.is_admin = true;
    renamed.note = Some("private".to_owned());

    let unchanged = audit_updated(&bob, &bob);
    assert!(!unchanged.has_changes());
    let updated = audit_updated(&bob, &renamed);
    assert!(updated.has_changes());
    updated.masked("password").await?;
    audit_deleted(&renamed).await?;

    let admin = User::admin().await?;
    let updated = entry(&admin, "updated").await?;
    assert_eq!(updated.subject.label, "Robert");
    assert_eq!(
        changes(&updated),
        json!([
            { "field": "name", "old": "Bob", "new": "Robert" },
            { "field": "is_admin", "old": false, "new": true },
            { "field": "password", "masked": true },
        ])
    );
    let deleted = entry(&admin, "deleted").await?;
    assert_eq!(deleted.subject.reference(), format!("user:{}", bob.id));
    assert_eq!(
        changes(&deleted),
        json!([
            { "field": "name", "old": "Robert" },
            { "field": "email", "old": "bob@example.com" },
            { "field": "is_admin", "old": true },
            { "field": "password", "masked": true },
        ])
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_signed_in_account_and_its_request_are_recorded(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;

    app.post("/rename")
        .acting_as(&ada)
        .header("x-request-id", "req-rename")
        .await
        .assert_no_content();

    let renamed = entry(&ada, "updated").await?;
    assert_eq!(renamed.actor, Actor::account("user", ada.id, "Ada"));
    assert_eq!(renamed.request_id.as_deref(), Some("req-rename"));
    // The test client sends from 127.0.0.1.
    assert_eq!(renamed.ip.as_deref(), Some("127.0.0.1"));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_guest_and_the_console_are_named_as_such(app: Application) -> laravel::Result<()> {
    app.post("/join").await.assert_created();
    let admin = User::admin().await?;

    let filter = AuditFilter {
        action: Some("created".to_owned()),
        ..AuditFilter::default()
    };
    let created = laravel_rust_audit::list(&admin, &filter).await?.into_items();
    // Newest first: the administrator made in the test itself, where no server or worker runs, then Eve by a guest.
    assert!(
        matches!(created[0].actor, Actor::Console { command: None, .. }),
        "{:?}",
        created[0].actor
    );
    assert_eq!(created[1].actor, Actor::Guest);
    assert_eq!(created[1].subject.label, "Eve");

    let by_guest = AuditFilter {
        actor: Some("guest".to_owned()),
        ..AuditFilter::default()
    };
    assert_eq!(laravel_rust_audit::list(&admin, &by_guest).await?.into_items().len(), 1);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn an_api_request_keeps_its_id_and_is_a_guest_until_told(app: Application) -> laravel::Result<()> {
    app.post("/api/sign-ups")
        .header("x-request-id", "req-api")
        .await
        .assert_created();
    let admin = User::admin().await?;
    let eve: i64 = User::query().filter(User::name.eq("Eve")).pluck(User::id).await?[0];

    let filter = AuditFilter {
        subject: Some(format!("user:{eve}")),
        ..AuditFilter::default()
    };
    let signed_up = laravel_rust_audit::list(&admin, &filter).await?.into_items();
    assert_eq!(signed_up[0].actor, Actor::Guest);
    assert_eq!(signed_up[0].request_id.as_deref(), Some("req-api"));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_token_names_its_holder_and_itself(_app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;
    act_as(&Actor::token("user", ada.id, "Ada", 7, "Laptop"));
    User::member().await?;

    let by_ada = AuditFilter {
        actor: Some(format!("user:{}", ada.id)),
        ..AuditFilter::default()
    };
    let entries = laravel_rust_audit::list(&ada, &by_ada).await?.into_items();
    assert_eq!(entries.len(), 1);
    assert!(matches!(
        &entries[0].actor,
        Actor::Token { token_id: 7, token_name, .. } if token_name == "Laptop"
    ));

    Ok(())
}

/// What the application does by itself while someone is signed in: the entry names the system and keeps the request,
/// and the next one names the account again.
#[laravel::test(app = common::create)]
async fn an_entry_names_whom_the_code_says_and_the_next_one_who_acts(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;

    app.post("/expire")
        .acting_as(&ada)
        .header("x-request-id", "req-expire")
        .await
        .assert_no_content();

    let expired = entry(&ada, "modules.switched").await?;
    assert_eq!(expired.actor, Actor::System);
    assert_eq!(expired.request_id.as_deref(), Some("req-expire"));
    assert_eq!(expired.ip.as_deref(), Some("127.0.0.1"));
    assert_eq!(
        entry(&ada, "updated").await?.actor,
        Actor::account("user", ada.id, "Ada")
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn an_application_writes_its_own_actions_without_secrets(app: Application) -> laravel::Result<()> {
    app.post("/modules").await.assert_no_content();
    let admin = User::admin().await?;

    let switched = entry(&admin, "modules.switched").await?;
    assert_eq!(switched.subject.reference(), "module:crm");
    assert_eq!(switched.subject.label, "CRM");
    assert_eq!(
        changes(&switched),
        json!([{ "field": "active", "old": false, "new": true }])
    );
    assert_eq!(
        serde_json::to_value(&switched.context)?,
        json!({ "api_key": "[removed]", "reason": "trial" })
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn secrets_are_masked_on_every_way_in(_app: Application) -> laravel::Result<()> {
    // Before it is written, an entry shows the names it holds, never their values.
    let pending = audit(MODULE_SWITCHED)
        .on(Subject::named("module", "crm"))
        .changed("password", "old-secret", "new-secret")
        .with("token", "sk-live");
    let shown = format!("{pending:?}");
    assert!(shown.contains("password") && shown.contains("token"), "{shown}");
    assert!(!shown.contains("secret") && !shown.contains("sk-"), "{shown}");
    drop(pending);

    audit(MODULE_SWITCHED)
        .on(Subject::named("module", "crm"))
        .changed("password", "old-secret", "new-secret")
        .changed("two_factor_recovery_codes", ["a"], ["b"])
        .changed(
            "settings",
            json!({ "api_key": "sk-old", "theme": "warm" }),
            json!({ "api_key": "sk-new" }),
        )
        .with("config", json!({ "nested": { "password": "hunter2" }, "area": "crm" }))
        .await?;
    let admin = User::admin().await?;

    let switched = entry(&admin, "modules.switched").await?;
    assert_eq!(
        changes(&switched),
        json!([
            { "field": "password", "masked": true },
            { "field": "two_factor_recovery_codes", "masked": true },
            {
                "field": "settings",
                "old": { "api_key": "[removed]", "theme": "warm" },
                "new": { "api_key": "[removed]" },
            },
        ])
    );
    assert_eq!(
        serde_json::to_value(&switched.context)?,
        json!({ "config": { "nested": { "password": "[removed]" }, "area": "crm" } })
    );
    let stored: Vec<db::Json<Value>> = db::table("audit_entries").pluck("changes").await?;
    let stored = serde_json::to_string(&stored.into_iter().map(|changes| changes.0).collect::<Vec<_>>())?;
    assert!(!stored.contains("secret") && !stored.contains("sk-"), "{stored}");

    Ok(())
}

/// The application whose `iban` is a secret, and whose `password_reset` is a yes or no.
fn create_with_own_secret_names() -> Application {
    common::configure_with(|| {
        common::provider().secret_names(SecretNames::default().also(["iban"]).except(["password_reset"]))
    })
    .create()
}

#[laravel::test(app = create_with_own_secret_names)]
async fn the_application_names_its_own_secrets_and_what_only_looks_like_one(_app: Application) -> laravel::Result<()> {
    audit(MODULE_SWITCHED)
        .on(Subject::named("module", "crm"))
        .changed("customer_iban", "DE01", "DE02")
        .changed("password_reset", false, true)
        .changed("password", "old-secret", "new-secret")
        .with("payout", json!({ "iban": "DE03", "bank": "Sparkasse" }))
        .await?;
    let admin = User::admin().await?;

    let switched = entry(&admin, "modules.switched").await?;
    assert_eq!(
        changes(&switched),
        json!([
            { "field": "customer_iban", "masked": true },
            { "field": "password_reset", "old": false, "new": true },
            { "field": "password", "masked": true },
        ])
    );
    assert_eq!(
        serde_json::to_value(&switched.context)?,
        json!({ "payout": { "iban": "[removed]", "bank": "Sparkasse" } })
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn an_account_kind_that_names_nobody_or_does_not_fit_is_refused(_app: Application) -> laravel::Result<()> {
    for kind in ["guest", "system", "console", "schedule", "Users", &"x".repeat(33)] {
        act_as(&Actor::account(kind, 1, "Impostor"));
        let refused = audit(MODULE_SWITCHED).on(Subject::named("module", "crm")).await;
        let error = refused.expect_err("an impostor kind is refused");
        assert!(error.to_string().contains("audit actor kind"), "{kind}: {error}");
    }

    act_as(&Actor::System);
    let named = audit(MODULE_SWITCHED)
        .on(Subject::named("module", "crm"))
        .by(&Actor::account("system", 1, "Impostor"))
        .await;
    let error = named.expect_err("an impostor kind is refused on the entry, too");
    assert!(error.to_string().contains("audit actor kind"), "{error}");
    assert_eq!(written().await?, []);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_functions_refuse_whoever_may_not_read(_app: Application) -> laravel::Result<()> {
    let bob = User::member().await?;
    let entry: i64 = db::table("audit_entries").value("id").await?.unwrap_or_default();

    let listed = laravel_rust_audit::list(&bob, &AuditFilter::default()).await;
    assert_eq!(listed.expect_err("Bob may not read").status(), 404);
    let found = laravel_rust_audit::find(&bob, entry).await;
    assert_eq!(found.expect_err("Bob may not read").status(), 404);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn an_action_nobody_declared_is_refused(_app: Application) -> laravel::Result<()> {
    let refused = laravel_rust_audit::audit(laravel_rust_audit::Action::new("modules.renamed"))
        .on(laravel_rust_audit::Subject::named("module", "crm"))
        .await;

    assert!(refused.is_err());
    assert_eq!(written().await?, []);

    Ok(())
}

#[laravel::test(app = common::create_without_ip)]
async fn without_ip_the_address_is_not_kept(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;
    app.post("/rename").acting_as(&ada).await.assert_no_content();

    let ips: Vec<Option<String>> = db::table("audit_entries").pluck("ip").await?;
    assert!(ips.iter().all(Option::is_none));
    assert!(entry(&ada, "updated").await?.request_id.is_some());

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_long_value_is_shortened_and_kept_readable(_app: Application) -> laravel::Result<()> {
    let long = "x".repeat(5000);
    let created = create!(User {
        name: long.as_str(),
        email: "long@example.com",
        password: "secret"
    })
    .await?;
    let admin = User::admin().await?;

    let filter = AuditFilter {
        subject: Some(format!("user:{}", created.id)),
        ..AuditFilter::default()
    };
    let entries = laravel_rust_audit::list(&admin, &filter).await?.into_items();
    let name = changes(&entries[0])[0]["new"].as_str().unwrap_or_default().to_owned();
    assert_eq!(name.chars().count(), 1000);
    assert!(name.ends_with('…'));
    assert_eq!(entries[0].subject.label.chars().count(), 255);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_table_refuses_an_actor_that_doesnt_fit_its_type(_app: Application) -> laravel::Result<()> {
    let row = |actor_type: &str, actor_id: Option<i64>, actor_label: Option<&str>, token: Option<i64>| {
        let token_name = token.map(|_| "Laptop");
        db::values! {
            occurred_at: laravel::now().timestamp(),
            action: "created",
            subject_type: "user",
            subject_id: "1",
            subject_label: "Ada",
            actor_type: actor_type,
            actor_id: actor_id,
            actor_label: actor_label,
            token_id: token,
            token_name: token_name,
            changes: db::Json(Vec::<Value>::new()),
        }
    };

    for refused in [
        row("guest", Some(1), None, None),
        row("system", None, Some("Ada"), None),
        row("user", None, Some("Ada"), None),
        row("user", None, Some("Ada"), Some(7)),
        row("console", None, None, Some(7)),
        row("console", Some(1), Some("audit:disable"), None),
        row("schedule", None, None, None),
    ] {
        let _refused: laravel::Error = db::table("audit_entries")
            .insert(refused)
            .await
            .expect_err("the table refuses it");
    }
    for kept in [
        row("user", Some(1), Some("Ada"), None),
        row("user", Some(1), Some("Ada"), Some(7)),
        row("console", None, None, None),
        row("console", None, Some("audit:disable"), None),
        row("schedule", None, Some("audit:prune"), None),
    ] {
        db::table("audit_entries").insert(kept).await?;
    }

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_table_refuses_an_agent_that_is_no_account_or_has_a_token(_app: Application) -> laravel::Result<()> {
    let row = |actor_id: Option<i64>, token: Option<i64>, principal: Option<&str>, session: Option<&str>| {
        let (actor_type, actor_label) = match actor_id {
            Some(_) => ("user", Some("Ada")),
            None => ("system", None),
        };
        db::values! {
            occurred_at: laravel::now().timestamp(),
            action: "created",
            subject_type: "user",
            subject_id: "1",
            subject_label: "Ada",
            actor_type: actor_type,
            actor_id: actor_id,
            actor_label: actor_label,
            token_id: token,
            token_name: token.map(|_| "Laptop"),
            agent_principal: principal,
            agent_session: session,
            changes: db::Json(Vec::<Value>::new()),
        }
    };

    for refused in [
        row(None, None, Some("person"), None),
        row(Some(1), Some(7), Some("person"), None),
        row(Some(1), None, None, Some("support")),
    ] {
        let _refused: laravel::Error = db::table("audit_entries")
            .insert(refused)
            .await
            .expect_err("the table refuses it");
    }
    for kept in [
        row(Some(1), None, Some("person"), None),
        row(Some(1), None, Some("job:42"), Some("support")),
    ] {
        db::table("audit_entries").insert(kept).await?;
    }

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_read_names_who_read_which_record_and_why_never_what_it_holds(_app: Application) -> laravel::Result<()> {
    let admin = User::admin().await?;
    let bob = User::member().await?;
    act_as(&Actor::account("user", admin.id, "Admin"));

    audit_read(&bob).with("reason", "export").await?;

    let read = entry(&admin, "read").await?;
    assert_eq!(read.subject.reference(), format!("user:{}", bob.id));
    assert_eq!(read.subject.label, bob.name);
    assert_eq!(serde_json::to_value(&read.actor)?["id"], json!(admin.id));
    assert_eq!(changes(&read), json!([]));
    assert_eq!(serde_json::to_value(&read.context)?, json!({ "reason": "export" }));

    Ok(())
}
