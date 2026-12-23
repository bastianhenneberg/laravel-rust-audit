//! Changes to many records by a query: an entry for each record, as one batch, with the query's condition and never
//! the values bound to it.

use std::sync::{Arc, Mutex};

use laravel::db::{self, values};
use laravel::model::{model, update};
use laravel::testing::prelude::*;
use laravel_rust_audit::{AuditEntry, AuditFilter, Auditable, Audited, audit_deleted_many, delete_many, update_many};
use serde_json::Value;

use crate::common::{self, User, written};

/// `count` members named `Member <n>`, written without the log, as an import would.
async fn members(count: usize) -> laravel::Result<()> {
    let rows: Vec<_> = (0..count)
        .map(|n| {
            values! {
                name: format!("Member {n}"),
                email: format!("member{n}@example.com"),
                password: "not hashed",
                is_admin: false,
            }
        })
        .collect();
    for rows in rows.chunks(1000) {
        db::table("users").insert(rows.to_vec()).await?;
    }
    Ok(())
}

/// Every entry, oldest first, as `admin` reads them.
async fn entries(admin: &User, filter: &AuditFilter) -> laravel::Result<Vec<AuditEntry>> {
    let mut entries = laravel_rust_audit::list(admin, filter).await?.into_items();
    entries.reverse();
    Ok(entries)
}

fn changes(entry: &AuditEntry) -> Value {
    serde_json::to_value(&entry.changes).unwrap_or_default()
}

#[laravel::test(app = common::create)]
async fn deleting_by_query_writes_an_entry_for_each_record_as_one_batch(_app: Application) -> laravel::Result<()> {
    let admin = User::admin().await?;
    let bob = User::member().await?;
    members(2).await?;
    let before = written().await?.len();

    let deleted = delete_many(User::query().filter(User::is_admin.eq(false)))
        .with("reason", "inactive")
        .with("api_key", "sk-123")
        .await?;

    assert_eq!(deleted, 3);
    assert_eq!(User::query().count().await?, 1);
    let filter = AuditFilter {
        action: Some("deleted".to_owned()),
        ..AuditFilter::default()
    };
    let deleted = entries(&admin, &filter).await?;
    assert_eq!(written().await?.len(), before + 3);
    assert_eq!(deleted.len(), 3);
    let batch = deleted[0].batch.clone().unwrap();
    assert_eq!(batch.records, 3);
    assert_eq!(batch.id.len(), 36);
    assert!(deleted.iter().all(|entry| entry.batch.as_ref() == Some(&batch)));
    let bob_entry = deleted
        .iter()
        .find(|entry| entry.subject.key == bob.id.to_string())
        .unwrap();
    assert_eq!(bob_entry.subject.label, "Bob");
    assert_eq!(
        changes(bob_entry),
        json!([
            { "field": "name", "old": "Bob" },
            { "field": "email", "old": "bob@example.com" },
            { "field": "is_admin", "old": false },
            { "field": "password", "masked": true },
        ])
    );
    assert_eq!(bob_entry.context["reason"], json!("inactive"));
    assert_eq!(bob_entry.context["api_key"], json!("[removed]"));
    let condition = bob_entry.context["condition"].as_str().unwrap_or_default();
    assert!(condition.contains("is_admin"), "{condition}");

    let of_batch = AuditFilter {
        batch: Some(batch.id.clone()),
        ..AuditFilter::default()
    };
    assert_eq!(entries(&admin, &of_batch).await?.len(), 3);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_condition_is_kept_without_the_values_bound_to_it(_app: Application) -> laravel::Result<()> {
    let admin = User::admin().await?;
    User::member().await?;

    delete_many(User::query().filter(User::email.eq("bob@example.com"))).await?;

    let filter = AuditFilter {
        action: Some("deleted".to_owned()),
        ..AuditFilter::default()
    };
    let entry = &entries(&admin, &filter).await?[0];
    let condition = entry.context["condition"].as_str().unwrap_or_default();
    assert!(condition.contains("email"), "{condition}");
    let stored: Vec<db::Json<Value>> = db::table("audit_entries")
        .filter(db::col("action").eq("deleted"))
        .pluck("context")
        .await?;
    assert!(
        !stored[0].0.to_string().contains("bob@example.com"),
        "{:?}",
        stored[0].0
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn updating_by_query_writes_what_changed_for_each_record(_app: Application) -> laravel::Result<()> {
    let admin = User::admin().await?;
    let bob = User::member().await?;
    let mut carol = User::member().await?;
    update!(carol {
        name: "Carol",
        email: "carol@example.com"
    })
    .await?;
    let before = written().await?.len();

    // The update moves the records out of the condition: they are read back all the same.
    let promoted = update_many(User::query().filter(User::is_admin.eq(false)), |members| {
        update!(members { is_admin: true })
    })
    .with("reason", "everyone helps")
    .await?;

    assert_eq!(promoted, 2);
    assert_eq!(written().await?.len(), before + 2);
    let filter = AuditFilter {
        actor: None,
        subject: Some(format!("user:{}", bob.id)),
        action: Some("updated".to_owned()),
        ..AuditFilter::default()
    };
    let bob_entry = &entries(&admin, &filter).await?[0];
    assert_eq!(
        changes(bob_entry),
        json!([{ "field": "is_admin", "old": false, "new": true }])
    );
    assert_eq!(bob_entry.batch.as_ref().map(|batch| batch.records), Some(2));
    assert_eq!(bob_entry.context["reason"], json!("everyone helps"));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_batch_counts_the_records_that_changed_not_the_ones_that_matched(_app: Application) -> laravel::Result<()> {
    let admin = User::admin().await?;
    User::member().await?;
    User::member().await?;
    let before = written().await?.len();

    // Three records match; the administrator already is one, so two change.
    update_many(User::query(), |everyone| update!(everyone { is_admin: true })).await?;

    assert_eq!(written().await?.len(), before + 2);
    let filter = AuditFilter {
        action: Some("updated".to_owned()),
        ..AuditFilter::default()
    };
    let promoted = entries(&admin, &filter).await?;
    assert_eq!(promoted.len(), 2);
    for entry in &promoted {
        assert_eq!(entry.batch.as_ref().map(|batch| batch.records), Some(2));
    }

    Ok(())
}

#[laravel::test(app = common::create)]
async fn an_update_that_changes_no_recorded_column_writes_no_entry(_app: Application) -> laravel::Result<()> {
    User::member().await?;
    let before = written().await?.len();

    let noted = update_many(User::query(), |users| {
        update!(users {
            note: Some("private".to_owned())
        })
    })
    .await?;

    assert_eq!(noted, 1);
    assert_eq!(written().await?.len(), before);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_masked_column_the_update_sets_is_recorded_as_changed(_app: Application) -> laravel::Result<()> {
    let admin = User::admin().await?;
    let bob = User::member().await?;

    update_many(User::query().filter(User::id.eq(bob.id)), |bob| {
        update!(bob { password: "reset" })
    })
    .masked(User::password)
    .await?;

    let filter = AuditFilter {
        subject: Some(format!("user:{}", bob.id)),
        action: Some("updated".to_owned()),
        ..AuditFilter::default()
    };
    let entry = &entries(&admin, &filter).await?[0];
    assert_eq!(changes(entry), json!([{ "field": "password", "masked": true }]));
    let stored: Vec<db::Json<Value>> = db::table("audit_entries").pluck("changes").await?;
    assert!(stored.iter().all(|changes| !changes.0.to_string().contains("reset")));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_query_that_matches_nothing_writes_no_entry(_app: Application) -> laravel::Result<()> {
    User::admin().await?;
    let before = written().await?.len();

    let deleted = delete_many(User::query().filter(User::name.eq("Nobody"))).await?;
    let updated = update_many(User::query().filter(User::name.eq("Nobody")), |nobody| {
        update!(nobody { is_admin: true })
    })
    .await?;
    audit_deleted_many::<User>(&[]).await?;

    assert_eq!((deleted, updated), (0, 0));
    assert_eq!(written().await?.len(), before);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_failing_update_leaves_every_record_and_writes_no_entry(_app: Application) -> laravel::Result<()> {
    User::member().await?;
    members(2).await?;
    let before = written().await?.len();

    let failed = update_many(User::query(), |users| async move {
        update!(users { is_admin: true }).await?;
        Err::<u64, _>(laravel::abort_with(500, "the update fails after it wrote"))
    })
    .await;

    assert!(failed.unwrap_err().to_string().contains("fails after it wrote"));
    assert_eq!(User::query().filter(User::is_admin.eq(true)).count().await?, 0);
    assert_eq!(written().await?.len(), before);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn many_records_take_a_few_statements_a_round_not_one_each(_app: Application) -> laravel::Result<()> {
    let admin = User::admin().await?;
    members(1201).await?;

    let queries = common::counting_queries();
    let deleted = delete_many(User::query().filter(User::is_admin.eq(false))).await?;

    assert_eq!(deleted, 1201);
    // Begin, the keys, three rounds of reading, deleting and writing the entries, commit.
    assert_eq!(queries.load(std::sync::atomic::Ordering::SeqCst), 1 + 1 + 3 * 3 + 1);
    let filter = AuditFilter {
        action: Some("deleted".to_owned()),
        ..AuditFilter::default()
    };
    let first = &entries(&admin, &filter).await?[0];
    assert_eq!(first.batch.as_ref().map(|batch| batch.records), Some(1201));
    let count: i64 = db::table("audit_entries")
        .filter(db::col("action").eq("deleted"))
        .count()
        .await?
        .try_into()
        .unwrap_or_default();
    assert_eq!(count, 1201);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn rows_deleted_by_sql_are_written_down_as_one_batch(_app: Application) -> laravel::Result<()> {
    let admin = User::admin().await?;
    members(3).await?;

    // MySQL returns no deleted rows, so the rows are read first, as an application there would.
    let gone = User::query().filter(User::is_admin.eq(false)).get().await?;
    let members = false;
    db::query!("DELETE FROM users WHERE is_admin = {members}")
        .delete()
        .await?;
    let queries = common::counting_queries();
    audit_deleted_many(&gone).with("reason", "cleanup").await?;

    // The entries in one statement, in a transaction of their own, so that a lost connection can't write them twice.
    assert_eq!(queries.load(std::sync::atomic::Ordering::SeqCst), 1 + 1 + 1);
    let filter = AuditFilter {
        action: Some("deleted".to_owned()),
        ..AuditFilter::default()
    };
    let deleted = entries(&admin, &filter).await?;
    assert_eq!(deleted.len(), 3);
    assert!(
        deleted
            .iter()
            .all(|entry| entry.batch.as_ref().map(|batch| batch.records) == Some(3))
    );
    assert_eq!(deleted[0].context["reason"], json!("cleanup"));
    assert!(!deleted[0].context.contains_key("condition"));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn switched_off_the_change_runs_and_nothing_is_written(_app: Application) -> laravel::Result<()> {
    User::member().await?;
    laravel_rust_audit::deactivate().await?;
    let before = written().await?.len();

    let deleted = delete_many(User::query()).await?;

    assert_eq!(deleted, 1);
    assert_eq!(written().await?.len(), before);

    Ok(())
}

/// Stored on the connection `second`, a database apart from the log's.
#[model(table = "ledger_lines", connection = "second")]
pub struct LedgerLine {
    pub id: i64,
    pub amount: i64,
}

impl Auditable for LedgerLine {
    fn audit_label(&self) -> String {
        format!("Line {}", self.id)
    }

    fn audited() -> Audited<Self> {
        Audited::columns().column(LedgerLine::amount)
    }
}

#[laravel::test(app = common::create)]
async fn a_model_on_a_connection_of_its_own_changes_in_a_transaction_on_that_connection(
    _app: Application,
) -> laravel::Result<()> {
    db::connection("second")?
        .schema()
        .create("ledger_lines", |table| {
            table.id();
            table.big_integer("amount");
        })
        .await?;
    let lines = || db::table("ledger_lines").connection("second");
    lines()
        .insert(vec![values! { amount: 1 }, values! { amount: 2 }])
        .await?;
    let before = written().await?.len();
    let statements = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&statements);
    db::listen(move |query| seen.lock().unwrap().push((query.connection.clone(), query.sql.clone())));

    let deleted = delete_many(LedgerLine::query()).await?;

    assert_eq!(deleted, 2);
    assert_eq!(lines().count().await?, 0);
    assert_eq!(written().await?.len(), before + 2);
    let on_second: Vec<String> = statements
        .lock()
        .unwrap()
        .iter()
        .filter(|(connection, _)| connection == "second")
        .map(|(_, sql)| sql.clone())
        .collect();
    // The change began a transaction on `second` before it read or deleted anything there.
    assert!(
        on_second
            .first()
            .is_some_and(|sql| sql.starts_with("BEGIN") || sql.starts_with("SAVEPOINT")),
        "{on_second:?}"
    );
    assert!(on_second.iter().any(|sql| sql.starts_with("delete")), "{on_second:?}");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_rows_are_locked_in_the_order_of_their_keys_before_they_change(_app: Application) -> laravel::Result<()> {
    User::member().await?;
    members(2).await?;
    let statements = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&statements);
    db::listen(move |query| {
        if let Ok(mut seen) = seen.lock() {
            seen.push((query.driver, query.sql.to_lowercase()));
        }
    });

    delete_many(User::query().filter(User::is_admin.eq(false))).await?;

    let statements = statements.lock().unwrap().clone();
    let locking = statements
        .iter()
        .position(|(_, sql)| sql.starts_with("select") && sql.contains("order by"))
        .unwrap_or_else(|| panic!("no ordered select: {statements:?}"));
    let deleting = statements
        .iter()
        .position(|(_, sql)| sql.starts_with("delete"))
        .unwrap_or_else(|| panic!("no delete: {statements:?}"));
    assert!(locking < deleting, "{statements:?}");
    let (driver, sql) = &statements[locking];
    assert!(sql.contains("\"id\" asc") || sql.contains("`id` asc"), "{sql}");
    // SQLite has no row locks and leaves the clause out.
    if *driver != db::Driver::Sqlite {
        assert!(sql.ends_with("for update"), "{sql}");
    }

    Ok(())
}

// A change counts only the records whose entries its reader sees, so that the count doesn't give away a hidden one;
// counting them costs a query only when something is hidden.
#[laravel::test(app = common::create)]
async fn a_change_counts_only_the_records_its_reader_sees(_app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;
    let hal = User::hidden_admin().await?;
    members(2).await?;
    update_many(User::query().filter(User::id.ne(ada.id)), |others| {
        update!(others { name: "Renamed" })
    })
    .await?;
    let updated = AuditFilter {
        action: Some("updated".to_owned()),
        ..AuditFilter::default()
    };
    let records = |entries: &[AuditEntry]| -> Vec<Option<u64>> {
        entries
            .iter()
            .map(|entry| entry.batch.as_ref().map(|batch| batch.records))
            .collect()
    };

    let queries = common::counting_queries();
    let for_ada = entries(&ada, &updated).await?;
    let queries_for_ada = queries.swap(0, std::sync::atomic::Ordering::SeqCst);
    let for_hal = entries(&hal, &updated).await?;
    let queries_for_hal = queries.load(std::sync::atomic::Ordering::SeqCst);

    assert_eq!(records(&for_ada), [Some(2), Some(2)]);
    assert_eq!(records(&for_hal), [Some(3), Some(3), Some(3)]);
    assert_eq!(queries_for_ada, queries_for_hal + 1);
    let shown = laravel_rust_audit::find(&ada, for_ada[0].id).await?;
    assert_eq!(shown.batch.map(|batch| batch.records), Some(2));

    Ok(())
}
