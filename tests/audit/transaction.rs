//! A watched model changed outside a transaction, which an application can have refused while it is developed.

use laravel::db;
use laravel::model::update;
use laravel::testing::prelude::*;

use crate::common::{self, User, written};

fn requiring_a_transaction() -> Application {
    common::configure_with(|| common::provider().require_transaction(true)).create()
}

#[laravel::test(app = requiring_a_transaction)]
async fn each_change_outside_a_transaction_ends_in_an_error_that_names_the_model(
    _app: Application,
) -> laravel::Result<()> {
    let created = User::member().await.unwrap_err();
    let mut bob = User::query().first_or_fail().await?;
    let updated = update!(bob { name: "Bo" }).await.unwrap_err();
    let deleted = bob.clone().delete().await.unwrap_err();

    for (error, change) in [(created, "created"), (updated, "updated"), (deleted, "deleted")] {
        let error = error.to_string();
        assert!(error.contains("common::User"), "{error}");
        assert!(
            error.contains(&format!("was {change} outside a transaction")),
            "{error}"
        );
    }
    // Each change was stored by then, and so is its entry.
    assert_eq!(User::query().count().await?, 0);
    assert_eq!(written().await?.len(), 3);

    Ok(())
}

#[laravel::test(app = requiring_a_transaction)]
async fn a_change_in_a_transaction_and_one_the_log_keeps_nothing_of_pass(_app: Application) -> laravel::Result<()> {
    let mut bob = db::transaction(async |_| User::member().await).await?;
    // The log doesn't watch the note.
    update!(bob { note: "on leave" }).await?;

    assert_eq!(written().await?.len(), 1);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn unless_required_a_change_outside_a_transaction_passes(_app: Application) -> laravel::Result<()> {
    User::member().await?;

    assert_eq!(written().await?.len(), 1);

    Ok(())
}
