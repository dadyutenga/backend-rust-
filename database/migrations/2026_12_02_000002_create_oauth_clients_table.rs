use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("oauth_clients", |table| {
            table.id();
            table.string("client_id").unique();
            table.string("name");
            table.string("secret_hash").nullable();
            table.json("redirect_uris");
            table.json("grant_types");
            table.json("scopes");
            table.integer("rate_limit_per_minute").nullable();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.timestamp("revoked_at").nullable();
            table.timestamps();
        })
        .await
}
