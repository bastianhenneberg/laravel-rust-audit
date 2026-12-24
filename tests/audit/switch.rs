//! Switching the log on and off: the switch and its entry are one change, also for two who switch at once.

use std::time::Duration;

use laravel::db;
use laravel::testing::prelude::*;
use laravel_rust_audit::{Actor, act_as, activate, deactivate, is_active};

use crate::common::{self, OwnDatabase, written};

/// The application with its features in the database, as outside a test.
fn storing_features() -> Application {
    common::configure().with_env("FEATURE_STORE", "database").create()
}

#[laravel::test(app = storing_features)]
async fn a_switch_whose_entry_cant_be_written_stays_as_it_was(_app: Application) -> laravel::Result<()> {
    // An actor whose kind the log can't store, so its entry fails.
    let nobody = Actor::account("No Kind", 1, "Nobody");
    act_as(&nobody);
    assert!(deactivate().await.is_err());
    assert!(is_active().await?, "still on");

    act_as(&Actor::System);
    deactivate().await?;
    act_as(&nobody);
    assert!(activate().await.is_err());
    assert!(!is_active().await?, "still off");
    let stored: Option<String> = db::table("features")
        .filter(db::col("name").eq("audit"))
        .value("value")
        .await?;
    assert_eq!(stored.as_deref(), Some("false"));
    assert_eq!(written().await?.len(), 1, "only the switch that worked");

    Ok(())
}

/// Both read the switch before either stores it, as the test holds its row until they wait for it.
#[laravel::test(app = common::beside_the_test_database)]
async fn two_who_switch_at_once_write_one_entry(_app: Application) -> laravel::Result<()> {
    if common::skipped_beside_postgres("two_who_switch_at_once_write_one_entry")? {
        return Ok(());
    }
    let database = OwnDatabase::make("switch").await?;
    let app = common::application_at(&database.url);

    let outcome = Box::pin(app.scope(async || {
        app.command("migrate --force").await.assert_successful();
        assert!(is_active().await?);
        let mut holding = db::begin().await?;
        holding
            .query("SELECT value FROM features WHERE name = 'audit' FOR UPDATE")
            .statement()
            .await?;
        // Each in a context of its own, as two requests are.
        let (first, second, ()) = laravel::task::join!(app.scope(deactivate), app.scope(deactivate), async {
            laravel::task::sleep(Duration::from_millis(500)).await;
            holding.commit().await.unwrap();
        });
        first?;
        second?;
        let still_on = app.scope(is_active).await?;
        written().await.map(|entries| (still_on, entries))
    }))
    .await;
    drop(app);
    database.drop().await?;

    let (still_on, entries) = outcome?;
    assert!(!still_on);
    assert_eq!(entries.len(), 1, "one switch, one entry: {entries:?}");

    Ok(())
}
