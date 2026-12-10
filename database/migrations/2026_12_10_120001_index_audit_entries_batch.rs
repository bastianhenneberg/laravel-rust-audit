use laravel::db::Connection;

/// Outside a transaction, so that PostgreSQL builds the index without holding up the writes of a large log.
pub async fn migrate(db: &Connection) -> laravel::Result<()> {
    db.schema()
        .alter("audit_entries", |table| {
            // The entries of one change of many records, in the order they were written...
            table.index(["batch_id", "id"]).online();
        })
        .await
}
