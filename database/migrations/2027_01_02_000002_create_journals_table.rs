use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("journals", |table| {
            table.id();
            table.string("name");
            table.string("slug").length(60).unique();
            table.string("primary_locale").length(10);
            table.string("issn_print").length(9).nullable();
            table.string("issn_online").length(9).nullable();
            table.timestamps();
        })
        .await
}
