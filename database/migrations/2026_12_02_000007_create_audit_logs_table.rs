use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_logs", |table| {
            table.id();
            table.foreign_id("actor_id").nullable().references("users").null_on_delete();
            table.string("action").index();
            table.string("subject_type");
            table.string("subject_id");
            table.json("metadata");
            table.string("ip_address").length(45).nullable();
            table.timestamp("created_at").index();
        })
        .await
}
