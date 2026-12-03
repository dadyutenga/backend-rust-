use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("api_request_logs", |table| {
            table.id();
            table.string("request_id").nullable();
            table.foreign_id("oauth_client_id").nullable().constrained().null_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("method").length(10);
            table.string("path");
            table.small_integer("status");
            table.integer("duration_ms");
            table.string("ip_address").length(45).nullable();
            table.text("user_agent").nullable();
            table.string("error").nullable();
            table.timestamp("created_at");

            table.index("created_at");
            table.index(["oauth_client_id", "created_at"]);
            table.index(["path", "created_at"]);
        })
        .await
}
