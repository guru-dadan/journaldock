use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Journal, JournalPolicy, User};

#[derive(Serialize)]
struct JournalItem {
    name: String,
    slug: String,
}

#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let journals: Vec<JournalItem> = Journal::accessible_to(&user)
        .order_by(Journal::name)
        .order_by(Journal::id)
        .get()
        .await?
        .into_iter()
        .map(|journal| JournalItem {
            name: journal.name,
            slug: journal.slug,
        })
        .collect();
    let can_create = user.can(JournalPolicy::create, ()).await?;

    Ok(inertia::render(
        "Dashboard",
        props! { journals => journals, canCreate => can_create },
    ))
}
