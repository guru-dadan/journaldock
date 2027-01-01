use laravel::db;
use laravel::model::create;

use crate::models::{Journal, JournalRole, Locale, Role, User};

pub struct NewJournal {
    pub name: String,
    pub slug: String,
    pub primary_locale: Locale,
    pub issn_print: Option<String>,
    pub issn_online: Option<String>,
}

/// Create a journal and make its creator the journal manager.
pub async fn create(creator: &User, journal: NewJournal) -> laravel::Result<Journal> {
    db::transaction(async |_| {
        let created = create!(Journal {
            name: &journal.name,
            slug: &journal.slug,
            primary_locale: journal.primary_locale,
            issn_print: journal.issn_print.clone(),
            issn_online: journal.issn_online.clone(),
        })
        .await?;

        create!(JournalRole {
            journal: &created,
            user: creator,
            role: Role::Manager,
        })
        .await?;

        Ok(created)
    })
    .await
}
