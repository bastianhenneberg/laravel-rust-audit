//! What the application declares is checked when it boots, not when an entry is written.

use laravel::testing::prelude::*;
use laravel_rust_audit::{Action, AuditServiceProvider};

use crate::common::{self, MODULE_SWITCHED, User};

/// Why booting fails, if it does.
async fn boot_fault(provider: fn() -> AuditServiceProvider<User>) -> Option<String> {
    common::configure_with(provider)
        .create()
        .boot()
        .await
        .err()
        .map(|error| error.to_string())
}

#[laravel::test]
async fn a_well_declared_application_boots() {
    assert_eq!(boot_fault(common::provider).await, None);
    assert_eq!(boot_fault(|| common::provider().keep_for(30.days())).await, None);
}

#[laravel::test]
async fn a_malformed_or_twice_declared_action_stops_the_boot() {
    for (provider, fault) in [
        (
            (|| common::provider().actions(&[Action::new("Modules Switched")])) as fn() -> _,
            "isn't lower-case letters",
        ),
        (|| common::provider().actions(&[MODULE_SWITCHED]), "is declared twice"),
        (|| common::provider().actions(&[Action::UPDATED]), "is declared twice"),
    ] {
        let error = boot_fault(provider).await.expect("booting should fail");
        assert!(error.contains(fault), "{error}");
    }
}

#[laravel::test]
async fn a_model_watched_twice_stops_the_boot() {
    let error = boot_fault(|| common::provider().audit::<User>())
        .await
        .expect("booting should fail");
    assert!(error.contains("audited twice"), "{error}");
}

#[laravel::test]
async fn entries_are_kept_for_at_least_thirty_days() {
    let error = boot_fault(|| common::provider().keep_for(29.days()))
        .await
        .expect("booting should fail");
    assert!(error.contains("at least 30 days"), "{error}");
}
