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
async fn the_entries_of_one_change_of_many_records_are_listed_on_the_console(app: Application) -> laravel::Result<()> {
    User::admin().await?;
    User::member().await?;
    laravel_rust_audit::delete_many(User::query().filter(User::is_admin.eq(false))).await?;
    let batch: String = db::table("audit_entries")
        .filter(db::col("batch_id").is_not_null())
        .value("batch_id")
        .await?
        .unwrap_or_default();

    app.command(&format!("audit:list --batch {batch}"))
        .await
        .assert_successful()
        .assert_output_contains("Bob")
        .assert_output_missing("Ada");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn switching_the_pages_is_written_to_the_log(app: Application) -> laravel::Result<()> {
    app.command("audit:disable")
        .await
        .assert_successful()
        .assert_error_output_contains("The audit log is off: nothing is recorded until it is on again.");
    assert!(!laravel_rust_audit::is_active().await?);
    // Switching to what it already is writes nothing.
    app.command("audit:disable").await.assert_successful();

    let switched = written().await?;
    assert_eq!(switched, [("audit.switched".to_owned(), "feature:audit".to_owned())]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn switching_the_log_on_again_is_written_too(app: Application) -> laravel::Result<()> {
    app.command("audit:disable").await.assert_successful();
    app.command("audit:enable")
        .await
        .assert_successful()
        .assert_error_output_contains("The audit log is on.");

    assert!(laravel_rust_audit::is_active().await?);
    assert_eq!(written().await?.len(), 2);

    Ok(())
}

/// The guide says so, and how to purge without it.
#[laravel::test(app = common::create)]
async fn purging_every_flag_switches_the_log_on_without_an_entry(app: Application) -> laravel::Result<()> {
    let is_active = async || app.scope(laravel_rust_audit::is_active).await;
    app.command("audit:disable").await.assert_successful();

    app.command("feature:purge --except-defined").await.assert_successful();
    app.command("feature:purge --except audit").await.assert_successful();
    assert!(!is_active().await?);

    app.command("feature:purge").await.assert_successful();
    assert!(is_active().await?);
    assert_eq!(written().await?.len(), 1, "only that it was switched off");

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

#[laravel::test(app = common::create)]
async fn the_scheduler_prunes_the_log_when_it_is_due(app: Application) -> laravel::Result<()> {
    app.travel_to((laravel::now() + 1.days()).in_tz("UTC")?.start_of_day()? + 3.hours() + 23.minutes());
    User::member().await?;
    User::member().await?;
    let ids: Vec<i64> = db::table("audit_entries").order_by("id").pluck("id").await?;
    db::table("audit_entries")
        .filter(db::col("id").eq(ids[0]))
        .update(db::values! { occurred_at: laravel::now().minus(366.days()).timestamp() })
        .await?;

    app.command("schedule:run").await.assert_successful();

    let left: Vec<i64> = db::table("audit_entries")
        .filter(db::col("id").le(ids[1]))
        .pluck("id")
        .await?;
    assert_eq!(left, [ids[1]]);

    Ok(())
}

fn pruning_at_dawn() -> Application {
    common::configure_with(|| common::provider().prune_daily_at("05:50")).create()
}

/// The log's pruning in the schedule, as `schedule:list --json` shows it.
async fn scheduled_pruning(app: &Application) -> laravel::Result<Option<serde_json::Value>> {
    let listed = app.command("schedule:list --json").await;
    listed.assert_successful();
    let tasks: Vec<serde_json::Value> = serde_json::from_str(listed.output().trim())?;

    Ok(tasks.into_iter().find(|task| {
        task["command"]
            .as_str()
            .is_some_and(|command| command.ends_with(" audit:prune"))
    }))
}

#[laravel::test(app = common::create)]
async fn the_log_prunes_itself_every_day_on_one_runner(app: Application) -> laravel::Result<()> {
    let pruning = scheduled_pruning(&app).await?.unwrap();

    assert_eq!(pruning["expression"], "23 3 * * *");
    assert_eq!(pruning["on_one_server"], true);

    Ok(())
}

#[laravel::test(app = pruning_at_dawn)]
async fn the_pruning_runs_at_the_time_the_application_set(app: Application) -> laravel::Result<()> {
    assert_eq!(scheduled_pruning(&app).await?.unwrap()["expression"], "50 5 * * *");

    Ok(())
}
