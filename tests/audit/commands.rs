//! The log's commands: listing, switching its pages, and deleting what is older than it keeps.

use laravel::db;
use laravel::model::update;
use laravel::testing::prelude::*;

use crate::common::{self, User, written};

#[laravel::test(app = common::create)]
async fn the_newest_entries_are_listed_on_the_console(app: Application) -> laravel::Result<()> {
    let mut ada = User::admin().await?;
    update!(ada { name: "Ada Lovelace" }).await?;

    app.command(&format!("audit:list --subject user:{} --action updated", ada.id))
        .await
        .assert_successful()
        .assert_output_contains("Ada Lovelace")
        .assert_output_contains("console");
    app.command("audit:list --action deleted")
        .await
        .assert_successful()
        .assert_error_output_contains("No entries.");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn switching_the_pages_is_written_to_the_log(app: Application) -> laravel::Result<()> {
    app.command("audit:disable")
        .await
        .assert_successful()
        .assert_error_output_contains("The audit log's pages are off; entries are still written.");
    assert!(!laravel_rust_audit::is_active().await?);
    // Switching to what it already is writes nothing.
    app.command("audit:disable").await.assert_successful();

    let switched = written().await?;
    assert_eq!(switched, [("audit.switched".to_owned(), "feature:audit".to_owned())]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn switching_the_pages_on_again_is_written_too(app: Application) -> laravel::Result<()> {
    app.command("audit:disable").await.assert_successful();
    app.command("audit:enable")
        .await
        .assert_successful()
        .assert_error_output_contains("The audit log's pages are on.");

    assert!(laravel_rust_audit::is_active().await?);
    assert_eq!(written().await?.len(), 2);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn entries_older_than_the_log_keeps_are_deleted(app: Application) -> laravel::Result<()> {
    for _ in 0..3 {
        User::member().await?;
    }
    let old = laravel::now().minus(366.days()).timestamp();
    let ids: Vec<i64> = db::table("audit_entries").order_by("id").pluck("id").await?;
    db::table("audit_entries")
        .filter(db::col("id").lt(ids[2]))
        .update(db::values! { occurred_at: old })
        .await?;

    app.command("audit:prune")
        .await
        .assert_successful()
        .assert_error_output_contains("Deleted 2 old entries.");

    let left: Vec<i64> = db::table("audit_entries").pluck("id").await?;
    assert_eq!(left, [ids[2]]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn pruning_works_through_more_than_one_batch(app: Application) -> laravel::Result<()> {
    let old = laravel::now().minus(400.days()).timestamp();
    let rows: Vec<_> = (0..2500)
        .map(|index| {
            db::values! {
                occurred_at: old,
                action: "created",
                subject_type: "user",
                subject_id: index.to_string(),
                subject_label: "Old",
                actor_type: "system",
                changes: db::Json(Vec::<serde_json::Value>::new()),
            }
        })
        .collect();
    for chunk in rows.chunks(500) {
        db::table("audit_entries").insert(chunk.to_vec()).await?;
    }

    app.command("audit:prune")
        .await
        .assert_successful()
        .assert_error_output_contains("Deleted 2500 old entries.");

    assert_eq!(db::table("audit_entries").count().await?, 0);

    Ok(())
}
