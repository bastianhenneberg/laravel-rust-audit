//! What the log records: every watched write with its actor, in the same transaction, and nothing else.

use laravel::db;
use laravel::model::{self, create, update};
use laravel::testing::prelude::*;
use laravel_rust_audit::{Actor, AuditFilter, act_as};
use serde_json::Value;

use crate::common::{self, User, written};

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
async fn writes_without_model_events_are_not_recorded(_app: Application) -> laravel::Result<()> {
    let bob = User::member().await?;
    update!(User::query().filter(User::id.eq(bob.id)) { name: "Robert" }).await?;
    let mut found = User::query().find(bob.id).await?.unwrap();
    model::without_events(async { update!(found { name: "Bobby" }).await }).await?;

    assert_eq!(written().await?.len(), 1);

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
    assert_eq!(
        renamed.actor,
        Actor::Account {
            kind: "user".to_owned(),
            id: ada.id,
            name: "Ada".to_owned()
        }
    );
    assert_eq!(renamed.request_id.as_deref(), Some("req-rename"));
    // The test client sends from 127.0.0.1.
    assert_eq!(renamed.ip.as_deref(), Some("127.0.0.1"));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_guest_and_the_system_are_named_as_such(app: Application) -> laravel::Result<()> {
    app.post("/join").await.assert_created();
    let admin = User::admin().await?;

    let filter = AuditFilter {
        action: Some("created".to_owned()),
        ..AuditFilter::default()
    };
    let created = laravel_rust_audit::list(&admin, &filter).await?.into_items();
    // Newest first: the administrator made in the test itself, then Eve by a guest.
    assert_eq!(created[0].actor, Actor::System);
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
async fn an_api_request_keeps_its_id_and_names_nobody_until_told(app: Application) -> laravel::Result<()> {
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
    assert_eq!(signed_up[0].actor, Actor::System);
    assert_eq!(signed_up[0].request_id.as_deref(), Some("req-api"));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_token_names_its_holder_and_itself(_app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;
    act_as(&Actor::Token {
        kind: "user".to_owned(),
        id: ada.id,
        name: "Ada".to_owned(),
        token_id: 7,
        token_name: "Laptop".to_owned(),
    });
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
            changes: db::Json(Vec::<Value>::new()),
        }
    };

    for refused in [
        row("guest", Some(1), None, None),
        row("system", None, Some("Ada"), None),
        row("user", None, Some("Ada"), None),
        row("user", Some(1), Some("Ada"), Some(7)),
    ] {
        let _refused: laravel::Error = db::table("audit_entries")
            .insert(refused)
            .await
            .expect_err("the table refuses it");
    }
    db::table("audit_entries")
        .insert(row("user", Some(1), Some("Ada"), None))
        .await?;

    Ok(())
}
