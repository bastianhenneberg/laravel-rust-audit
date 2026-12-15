//! The log's tools for MCP clients: for the same people as the pages, with the same answers.

use laravel::db;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel_rust_audit::{Actor, AuditFilter};
use serde_json::Value;

use crate::common::User;
use crate::common::mcp::{call, create_mcp, rpc, token, writing_token};

const NOT_FOUND: &str = "[mcp-access.not_found] Not found.";

async fn first_entry() -> laravel::Result<i64> {
    Ok(db::table("audit_entries")
        .order_by("id")
        .value("id")
        .await?
        .unwrap_or_default())
}

#[laravel::test(app = create_mcp)]
async fn a_client_without_a_token_is_turned_away(app: Application) -> laravel::Result<()> {
    User::member().await?;
    let entry = first_entry().await?;

    for (tool, arguments) in [
        ("audit_entries_list", json!({})),
        ("audit_entry_show", json!({ "id": entry })),
    ] {
        rpc(&app, "", "tools/call", json!({ "name": tool, "arguments": arguments }))
            .await
            .assert_unauthorized();
    }

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn someone_who_may_not_read_finds_nothing_before_their_arguments_are_read(
    app: Application,
) -> laravel::Result<()> {
    let bob = User::member().await?;
    let robot = create!(User {
        name: "Robot",
        email: "robot@example.com",
        password: "secret",
        is_admin: true
    })
    .await?;
    let entry = first_entry().await?;

    for holder in [&bob, &robot] {
        let token = token(holder).await?;
        for (tool, arguments) in [
            ("audit_entries_list", json!({})),
            ("audit_entry_show", json!({ "id": entry })),
            // Arguments that would be refused tell no more: the right comes first.
            ("audit_entries_list", json!({ "from": "yesterday" })),
            ("audit_entry_show", json!({ "id": "x" })),
            ("audit_entry_show", json!({})),
        ] {
            let refused = call(&app, &token, tool, arguments).await;
            assert_eq!(refused["isError"], json!(true), "{tool}");
            assert_eq!(refused["content"][0]["text"], json!(NOT_FOUND), "{tool}");
        }
    }

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn invalid_arguments_are_named_by_their_field(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;
    let token = token(&ada).await?;

    for (tool, arguments, field) in [
        ("audit_entry_show", json!({}), "id"),
        ("audit_entry_show", json!({ "id": 0 }), "id"),
        ("audit_entries_list", json!({ "action": "x".repeat(65) }), "action"),
        ("audit_entries_list", json!({ "batch": "x".repeat(37) }), "batch"),
    ] {
        let invalid = call(&app, &token, tool, arguments).await;
        assert_eq!(invalid["isError"], json!(true), "{tool}");
        assert!(
            invalid["structuredContent"]["errors"][field][0].is_string(),
            "{tool}: {invalid}"
        );
    }
    let missing = call(&app, &token, "audit_entry_show", json!({ "id": 999_999 })).await;
    assert_eq!(missing["content"][0]["text"], json!(NOT_FOUND));

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn a_filter_with_a_control_character_is_left_out(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;
    let token = token(&ada).await?;

    for (field, value) in [
        ("action", "crea\u{0}ted"),
        ("subject", "user:1\u{0}x"),
        ("actor", "us\u{0}er:1"),
        ("batch", "0b6c\u{0}x"),
    ] {
        let listed = call(&app, &token, "audit_entries_list", json!({ field: value })).await;
        assert_eq!(listed["isError"], json!(false), "{field}: {listed}");
        assert_eq!(
            listed["structuredContent"]["entries"].as_array().map(Vec::len),
            Some(1),
            "{field}"
        );
        assert_eq!(listed["structuredContent"]["query"][field], Value::Null, "{field}");
    }

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn the_tools_answer_as_the_pages_do(app: Application) -> laravel::Result<()> {
    let mut ada = User::admin().await?;
    update!(ada { name: "Ada Lovelace" }).await?;
    let token = token(&ada).await?;

    let listed = call(&app, &token, "audit_entries_list", json!({ "action": "updated" })).await;
    assert_eq!(listed["isError"], json!(false));
    let listed = &listed["structuredContent"];
    assert_eq!(listed["entries"].as_array().map(Vec::len), Some(1));
    assert_eq!(listed["entries"][0]["action_label"], json!("Updated"));
    assert_eq!(listed["entries"][0]["changes"][0]["label"], json!("Name"));
    assert_eq!(listed["entries"][0]["href"], Value::Null);
    assert_eq!(listed["next"], Value::Null);
    assert_eq!(listed["query"]["action"], json!("updated"));

    let id = listed["entries"][0]["id"].clone();
    let shown = call(&app, &token, "audit_entry_show", json!({ "id": id })).await;
    assert_eq!(shown["structuredContent"]["batch"], Value::Null);
    assert_eq!(shown["structuredContent"]["subject"]["label"], json!("Ada Lovelace"));
    assert_eq!(shown["structuredContent"]["changes"][0]["new"], json!("Ada Lovelace"));

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn the_tools_are_listed_with_what_they_do(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;
    let token = token(&ada).await?;

    let response = rpc(&app, &token, "tools/list", json!({})).await;
    response.assert_ok();
    let tools = response.json()["result"]["tools"].clone();
    let names: Vec<&str> = tools
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert!(
        names.contains(&"audit_entries_list") && names.contains(&"audit_entry_show"),
        "{names:?}"
    );
    assert!(
        tools
            .as_array()
            .into_iter()
            .flatten()
            .all(|tool| tool["annotations"]["readOnlyHint"] == json!(true)
                || !tool["name"].as_str().unwrap_or_default().starts_with("audit_")),
        "{tools}"
    );

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn a_change_through_mcp_names_the_tokens_holder_and_the_token(app: Application) -> laravel::Result<()> {
    let bob = User::member().await?;
    let token = writing_token(&bob).await?;

    let answer = call(&app, &token, "users_promote_self", json!({})).await;
    assert_eq!(answer["isError"], json!(false), "{answer}");

    let promoted = AuditFilter {
        action: Some("updated".to_owned()),
        ..AuditFilter::default()
    };
    let bob = User::query().find(bob.id).await?.unwrap();
    let entries = laravel_rust_audit::list(&bob, &promoted).await?.into_items();
    assert_eq!(entries.len(), 1);
    assert!(
        matches!(
            &entries[0].actor,
            Actor::Token { kind, id, name, token_name, .. }
                if kind == "user" && *id == bob.id && name == "Bob" && token_name == "Laptop"
        ),
        "{:?}",
        entries[0].actor
    );
    assert!(entries[0].request_id.is_some());

    Ok(())
}

/// The names of the tools a token sees.
async fn listed(app: &Application, token: &str) -> Vec<String> {
    let response = rpc(app, token, "tools/list", json!({})).await;
    response.assert_ok();
    response.json()["result"]["tools"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
        .collect()
}

#[laravel::test(app = create_mcp)]
async fn switched_off_the_logs_tools_are_gone_and_the_others_keep_their_own_switch(
    app: Application,
) -> laravel::Result<()> {
    let ada = User::admin().await?;
    let token = writing_token(&ada).await?;

    laravel_rust_audit::deactivate().await?;
    assert_eq!(listed(&app, &token).await, ["users_promote_self"]);
    let answer = rpc(
        &app,
        &token,
        "tools/call",
        json!({ "name": "audit_entries_list", "arguments": {} }),
    )
    .await;
    assert_eq!(
        answer.json()["error"]["message"],
        json!("Unknown tool: audit_entries_list")
    );

    laravel::feature::deactivate(crate::common::mcp::promoting).await?;
    assert_eq!(listed(&app, &token).await, Vec::<String>::new());

    laravel_rust_audit::activate().await?;
    let names = listed(&app, &token).await;
    assert!(names.contains(&"audit_entries_list".to_owned()), "{names:?}");
    assert!(!names.contains(&"users_promote_self".to_owned()), "{names:?}");

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn the_list_narrows_to_one_change_of_many_records(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;
    User::member().await?;
    laravel_rust_audit::delete_many(User::query().filter(User::is_admin.eq(false))).await?;
    let batch: String = db::table("audit_entries")
        .filter(db::col("batch_id").is_not_null())
        .value("batch_id")
        .await?
        .unwrap_or_default();
    let token = token(&ada).await?;

    let listed = call(&app, &token, "audit_entries_list", json!({ "batch": batch })).await;

    let listed = &listed["structuredContent"];
    assert_eq!(listed["entries"].as_array().map(Vec::len), Some(1));
    assert_eq!(listed["entries"][0]["action"], json!("deleted"));
    assert_eq!(listed["entries"][0]["batch"], json!({ "id": batch, "records": 1 }));
    assert_eq!(listed["query"]["batch"], json!(batch));

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn entries_about_a_hidden_account_are_not_there_in_the_tools(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;
    let hal = User::hidden_admin().await?;
    let about_hal: i64 = db::table("audit_entries")
        .filter(db::col("subject_id").eq(hal.id.to_string()))
        .value("id")
        .await?
        .unwrap_or_default();
    assert!(about_hal > 0);

    let ada_token = token(&ada).await?;
    let listed = call(&app, &ada_token, "audit_entries_list", json!({})).await;
    let labels: Vec<_> = listed["structuredContent"]["entries"]
        .as_array()
        .map_or_default(|entries| entries.iter().map(|entry| entry["subject"]["label"].clone()).collect());
    assert_eq!(labels, [json!("Ada")], "{listed}");
    let shown = call(&app, &ada_token, "audit_entry_show", json!({ "id": about_hal })).await;
    assert_eq!(shown["isError"], json!(true), "{shown}");
    assert_eq!(shown["content"][0]["text"], json!(NOT_FOUND));
    let filtered = call(
        &app,
        &ada_token,
        "audit_entries_list",
        json!({ "subject": format!("user:{}", hal.id) }),
    )
    .await;
    assert_eq!(filtered["structuredContent"]["entries"], json!([]));

    let hal_token = token(&hal).await?;
    let shown = call(&app, &hal_token, "audit_entry_show", json!({ "id": about_hal })).await;
    assert_eq!(shown["isError"], json!(false), "{shown}");

    Ok(())
}

// The token can keep more from its holder than the person doesn't see: an everyday one doesn't show the other
// administrators' entries, which the same person sees through a token that writes and on the pages.
#[laravel::test(app = create_mcp)]
async fn an_everyday_token_doesnt_see_what_its_holder_keeps_from_it(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;
    let bea = create!(User {
        name: "Bea",
        email: "bea@example.com",
        password: "secret",
        is_admin: true
    })
    .await?;
    let about_bea: i64 = db::table("audit_entries")
        .filter(db::col("subject_id").eq(bea.id.to_string()))
        .value("id")
        .await?
        .unwrap_or_default();
    let labels = |listed: &Value| -> Vec<Value> {
        listed["structuredContent"]["entries"]
            .as_array()
            .map_or_default(|entries| entries.iter().map(|entry| entry["subject"]["label"].clone()).collect())
    };

    let everyday = token(&ada).await?;
    let listed = call(&app, &everyday, "audit_entries_list", json!({})).await;
    assert_eq!(labels(&listed), [json!("Ada")], "{listed}");
    let shown = call(&app, &everyday, "audit_entry_show", json!({ "id": about_bea })).await;
    assert_eq!(shown["content"][0]["text"], json!(NOT_FOUND), "{shown}");

    let writing = writing_token(&ada).await?;
    let listed = call(&app, &writing, "audit_entries_list", json!({})).await;
    assert_eq!(labels(&listed), [json!("Bea"), json!("Ada")], "{listed}");
    let shown = call(&app, &writing, "audit_entry_show", json!({ "id": about_bea })).await;
    assert_eq!(shown["isError"], json!(false), "{shown}");

    let on_the_page = laravel_rust_audit::list(&ada, &AuditFilter::default()).await?;
    assert_eq!(on_the_page.items().len(), 2);

    Ok(())
}

// The token's own list names nothing for a token that writes; what the person doesn't see stays hidden all the same.
#[laravel::test(app = create_mcp)]
async fn a_token_that_keeps_nothing_back_still_doesnt_show_what_the_person_doesnt_see(
    app: Application,
) -> laravel::Result<()> {
    let ada = User::admin().await?;
    let hal = User::hidden_admin().await?;
    let about_hal: i64 = db::table("audit_entries")
        .filter(db::col("subject_id").eq(hal.id.to_string()))
        .value("id")
        .await?
        .unwrap_or_default();
    assert!(about_hal > 0);

    let writing = writing_token(&ada).await?;
    let listed = call(&app, &writing, "audit_entries_list", json!({})).await;
    let labels: Vec<_> = listed["structuredContent"]["entries"]
        .as_array()
        .map_or_default(|entries| entries.iter().map(|entry| entry["subject"]["label"].clone()).collect());
    assert_eq!(labels, [json!("Ada")], "{listed}");
    let shown = call(&app, &writing, "audit_entry_show", json!({ "id": about_hal })).await;
    assert_eq!(shown["content"][0]["text"], json!(NOT_FOUND), "{shown}");

    let on_the_page = laravel_rust_audit::list(&ada, &AuditFilter::default()).await?;
    assert_eq!(on_the_page.items().len(), labels.len());

    Ok(())
}
