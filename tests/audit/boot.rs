//! What the application declares is checked when it boots, not when an entry is written.

use laravel::model::model;
use laravel::testing::prelude::*;
use laravel_rust_audit::{Action, AuditServiceProvider, Auditable, Audited, SecretNames};

use crate::common::{self, MODULE_SWITCHED, User};

/// Why booting fails, if it does.
async fn boot_fault(provider: fn() -> AuditServiceProvider<User>) -> Option<String> {
    let app = common::configure_with(provider).create();
    let fault = app.boot().await.err().map(|error| error.to_string());
    common::close(app).await;
    fault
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
        (
            || common::provider().actions(&[Action::UPDATED]),
            "is one of the log's own",
        ),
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

#[model]
pub struct Device {
    pub id: i64,
    pub name: String,
    pub api_token: String,
}

impl Auditable for Device {
    fn audit_label(&self) -> String {
        self.name.clone()
    }

    fn audited() -> Audited<Self> {
        Audited::columns().column(Device::name).column(Device::api_token)
    }
}

#[laravel::test]
async fn a_secret_recorded_with_its_values_stops_the_boot() {
    let error = boot_fault(|| common::provider().audit::<Device>())
        .await
        .expect("booting should fail");
    assert!(
        error.contains("`device.api_token` looks like a secret; record it with `Audited::masked`"),
        "{error}"
    );
}

#[laravel::test]
async fn the_secret_names_decide_before_or_after_the_model_is_named() {
    assert_eq!(
        boot_fault(|| common::provider()
            .audit::<Device>()
            .secret_names(SecretNames::default().except(["api_token"])))
        .await,
        None
    );
    assert_eq!(
        boot_fault(|| common::provider()
            .secret_names(SecretNames::default().except(["api_token"]))
            .audit::<Device>())
        .await,
        None
    );
    let error = boot_fault(|| {
        common::provider()
            .secret_names(SecretNames::default().also(["name"]).except(["api_token"]))
            .audit::<Device>()
    })
    .await
    .expect("booting should fail");
    assert!(error.contains(".name` looks like a secret"), "{error}");
}
