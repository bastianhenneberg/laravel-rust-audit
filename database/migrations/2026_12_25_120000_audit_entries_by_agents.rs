use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("audit_entries", |table| {
            // An agent that acted as the account, without a token: whom it acted for and in which session...
            table.string("agent_principal").length(256).nullable();
            table.string("agent_session").length(256).nullable();
            table.check(
                "audit_entries_agent_check",
                (col("agent_principal").is_null() & col("agent_session").is_null())
                    | (col("agent_principal").is_not_null()
                        & col("actor_id").is_not_null()
                        & col("token_id").is_null()),
            );
        })
        .await
}
