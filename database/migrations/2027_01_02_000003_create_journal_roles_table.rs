use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("journal_roles", |table| {
            table.id();
            table.foreign_id("journal_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role").length(30);
            table.timestamps();

            table.unique(["journal_id", "user_id", "role"]);
            table.index(["user_id", "journal_id"]);
        })
        .await
}
