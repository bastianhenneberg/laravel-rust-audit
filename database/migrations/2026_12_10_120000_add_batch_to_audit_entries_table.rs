use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("audit_entries", |table| {
            // A change of many records at once: the same id on each of its entries, and how many records it changed...
            table.string("batch_id").length(36).nullable();
            table.big_integer("batch_size").nullable();
            table.check(
                "audit_entries_batch_check",
                (col("batch_id").is_null() & col("batch_size").is_null())
                    | (col("batch_id").is_not_null() & col("batch_size").gt(0)),
            );
        })
        .await
}
