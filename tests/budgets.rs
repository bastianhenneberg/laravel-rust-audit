//! The queries the log's routes cost, as a page and as JSON, with few and with many entries. Its own binary, as
//! `db::listen` hears every query of the process.

#[expect(dead_code, reason = "the shared test application; this binary takes only part of it")]
#[path = "audit/common.rs"]
mod common;

use std::sync::atomic::Ordering;

use common::{User, counting_queries};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

/// The queries of `url` for `ada`, as JSON and, with the pages, as a page; each counted on a second visit.
async fn cost(app: &Application, ada: &User, url: &str) -> Vec<(&'static str, usize)> {
    let mut costs = Vec::new();
    app.get(url)
        .header("accept", "application/json")
        .acting_as(ada)
        .await
        .assert_ok();
    let queries = counting_queries();
    app.get(url)
        .header("accept", "application/json")
        .acting_as(ada)
        .await
        .assert_ok();
    costs.push(("json", queries.load(Ordering::SeqCst)));

    #[cfg(feature = "ui")]
    costs.push(("page", page_cost(app, ada, url).await));

    costs
}

/// The queries of `url` as a page for `ada`, counted on a second visit.
#[cfg(feature = "ui")]
async fn page_cost(app: &Application, ada: &User, url: &str) -> usize {
    app.get(url).acting_as(ada).await.assert_inertia();
    let queries = counting_queries();
    app.get(url).acting_as(ada).await.assert_inertia();

    queries.load(Ordering::SeqCst)
}

/// `names` as new accounts, each renaming itself in the browser, a module switched and the accounts deleted together
/// with a reason: entries by as many people, on as many subjects, and one batch of that many records. Returns the
/// batch's id and the id of its first entry.
async fn written_by(app: &Application, names: &[&str]) -> laravel::Result<(String, i64)> {
    for name in names {
        let user = create!(User {
            name: *name,
            email: format!("{name}@example.com"),
            password: "secret"
        })
        .await?;
        app.post("/rename").acting_as(&user).await.assert_no_content();
        app.post("/modules").await.assert_no_content();
    }
    laravel_rust_audit::delete_many(User::query().filter(User::name.eq("Ada Lovelace")))
        .with("reason", "inactive")
        .await?;
    let batches: Vec<String> = db::table("audit_entries")
        .filter(db::col("batch_id").is_not_null())
        .order_by("id")
        .pluck("batch_id")
        .await?;
    let batch = batches.last().cloned().unwrap_or_default();
    let entry: i64 = db::table("audit_entries")
        .filter(db::col("batch_id").eq(batch.as_str()))
        .order_by("id")
        .value("id")
        .await?
        .unwrap_or_default();

    Ok((batch, entry))
}

#[laravel::test(app = common::create)]
async fn each_route_costs_the_same_queries_however_many_entries_people_and_records_it_shows(
    app: Application,
) -> laravel::Result<()> {
    let ada = create!(User {
        name: "Admin",
        email: "admin@example.com",
        password: "secret",
        is_admin: true
    })
    .await?;
    let urls = |(batch, entry): (String, i64)| {
        [
            "/admin/audit".to_owned(),
            format!("/admin/audit?batch={batch}"),
            format!("/admin/audit/{entry}"),
        ]
    };

    let mut few = Vec::new();
    for url in urls(written_by(&app, &["Bob"]).await?) {
        few.push((cost(&app, &ada, &url).await, url));
    }
    let mut many = Vec::new();
    for url in urls(written_by(&app, &["Cara", "Dan", "Eve", "Fay"]).await?) {
        many.push((cost(&app, &ada, &url).await, url));
    }

    for ((few, url), (many, _)) in few.iter().zip(&many) {
        assert_eq!(many, few, "{url}");
    }
    // Whom the viewer may not see, as the application answers, and the entries with the cursor's look ahead and the
    // size of their batches; the switch is in the memory feature store here.
    let budgets = [2, 2, 2];
    for ((costs, url), budget) in few.iter().zip(budgets) {
        assert!(costs.iter().all(|(_, used)| *used == budget), "{url}: {costs:?}");
    }

    // The same queries for an action of the application's own, whether it brings its own transaction or not: alone,
    // its entry gets one, so that a lost connection can't write it twice; in the application's transaction it joins
    // that one and costs no savepoint of its own.
    let alone = counting_queries();
    switched_module().await?;
    let alone = alone.load(Ordering::SeqCst);
    let joined = counting_queries();
    db::transaction(async |_| switched_module().await).await?;
    let joined = joined.load(Ordering::SeqCst);
    assert_eq!(
        joined, alone,
        "the transaction's begin and end, in place of the entry's own"
    );

    Ok(())
}

async fn switched_module() -> laravel::Result<()> {
    laravel_rust_audit::audit(common::MODULE_SWITCHED)
        .on(laravel_rust_audit::Subject::named("module", "crm"))
        .changed("active", false, true)
        .await
}
