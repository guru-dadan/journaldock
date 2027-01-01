use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use super::{access, admin};
use crate::http::middleware::LOCALE_SESSION_KEY;
use crate::models::Locale;

#[laravel::input]
#[validate(anyone)]
pub struct ChooseLanguage {
    locale: Locale,
}

pub async fn edit(session: Session) -> laravel::Result<Page> {
    access::check(&session)?;

    Ok(inertia::render("Setup/Language", props! {}))
}

pub async fn update(session: Session, Valid(form): Valid<ChooseLanguage>) -> laravel::Result<Redirect> {
    access::check(&session)?;
    session.put(LOCALE_SESSION_KEY, form.locale);

    Ok(redirect!(admin::create))
}
