use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("oauth_authorization_codes", |table| {
            table.id();
            table.string("code_hash").unique();
            table.string("grant_id").index();
            table.foreign_id("oauth_client_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.json("scopes");
            table.text("redirect_uri");
            table.string("code_challenge");
            table.string("code_challenge_method").length(10);
            table.timestamp("expires_at").index();
            table.timestamp("used_at").nullable();
            table.timestamps();
        })
        .await
}
