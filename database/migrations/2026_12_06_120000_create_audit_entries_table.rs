use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_entries", |table| {
            table.id();
            table.timestamp("occurred_at");
            table.string("action").length(64);
            // What was changed: a model by its morph name and key, or something an application names...
            table.string("subject_type").length(32);
            table.string("subject_id").length(64);
            table.string("subject_label");
            // Who changed it: `guest` and `system` name nobody, `console` the command where known, `schedule` the task;
            // an account by kind and id, with the name it had...
            table.string("actor_type").length(32);
            table.big_integer("actor_id").nullable();
            table.string("actor_label").nullable();
            // The token they acted with; kept after it is revoked, so no foreign key...
            table.big_integer("token_id").nullable();
            table.string("token_name").nullable();
            table.jsonb("changes");
            table.jsonb("context").nullable();
            table.string("request_id").length(128).nullable();
            table.string("ip").length(45).nullable();

            let account = col("actor_type").ne("guest")
                & col("actor_type").ne("system")
                & col("actor_type").ne("console")
                & col("actor_type").ne("schedule");
            table.check(
                "audit_entries_actor_check",
                ((col("actor_type").eq("guest") | col("actor_type").eq("system"))
                    & col("actor_id").is_null()
                    & col("actor_label").is_null())
                    | (col("actor_type").eq("console") & col("actor_id").is_null())
                    | (col("actor_type").eq("schedule") & col("actor_id").is_null() & col("actor_label").is_not_null())
                    | (account & col("actor_id").is_not_null() & col("actor_label").is_not_null()),
            );
            table.check(
                "audit_entries_token_holder_check",
                col("token_id").is_null() | col("actor_id").is_not_null(),
            );
            table.check(
                "audit_entries_token_check",
                (col("token_id").is_null() & col("token_name").is_null())
                    | (col("token_id").is_not_null() & col("token_name").is_not_null()),
            );

            // Listed newest first, and pruned by age...
            table.index(["occurred_at", "id"]);
            // The history of one record, and what one person did...
            table.index(["subject_type", "subject_id", "occurred_at"]);
            table.index(["actor_type", "actor_id", "occurred_at"]);
            table.index(["action", "occurred_at"]);
        })
        .await
}
