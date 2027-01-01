use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::invalid;

use super::public;
use crate::actions;
use crate::actions::journals::NewJournal;
use crate::models::{Journal, JournalPolicy, Locale, User};
use crate::rules::{Issn, Slug};

#[laravel::input]
#[validate(authorize(JournalPolicy::create))]
pub struct StoreJournal {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(bail, required, max_length(60), Slug, unique(Journal::slug), label = "address")]
    slug: String,
    #[validate(label = "language")]
    primary_locale: Locale,
    #[transform(uppercase)]
    #[validate(Issn)]
    issn_print: Option<String>,
    #[transform(uppercase)]
    #[validate(Issn)]
    issn_online: Option<String>,
}

pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(JournalPolicy::create, ()).await?;
    let first = !Journal::query().exists().await?;

    Ok(inertia::render(
        "Journals/Create",
        props! { first => first, address => format!("{}/", url::to("/j")) },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StoreJournal>,
) -> laravel::Result<Redirect> {
    let journal = NewJournal {
        name: form.name,
        slug: form.slug,
        primary_locale: form.primary_locale,
        issn_print: form.issn_print,
        issn_online: form.issn_online,
    };

    match actions::journals::create(&user, journal).await {
        Ok(journal) => Ok(redirect!(show, &journal.slug).with("status", lang::get!("The journal has been created."))),
        // Someone else took the address after it was checked...
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(slug => "The address has already been taken.")
        }
        Err(error) => Err(error),
    }
}

pub async fn show(Authenticated(user): Authenticated<User>, Params(slug): Params<String>) -> laravel::Result<Page> {
    let journal = Journal::accessible_to(&user)
        .filter(Journal::slug.eq(&slug))
        .first()
        .await?
        .or_abort(404)?;
    let address = route!(public::journals::show, &journal)?;

    Ok(inertia::render(
        "Journals/Show",
        props! {
            name => journal.name,
            primaryLocale => journal.primary_locale,
            issnPrint => journal.issn_print,
            issnOnline => journal.issn_online,
            address => address,
        },
    ))
}
