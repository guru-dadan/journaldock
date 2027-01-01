use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // This table always holds exactly one row, which `SiteSetting::ID` names.
    tx.schema()
        .create("site_settings", |table| {
            table.id();
            table.string("locale").length(10).default("en");
            table.timestamp("setup_completed_at").nullable();
            table.timestamps();
        })
        .await?;

    laravel::db::query!("INSERT INTO site_settings (id, created_at, updated_at) VALUES (1, NOW(), NOW())")
        .insert()
        .await?;

    Ok(())
}
