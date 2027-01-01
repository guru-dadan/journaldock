use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;

use super::access;
use crate::actions;
use crate::http::handlers::journals;
use crate::models::{Locale, User};

#[laravel::input]
#[validate(anyone)]
pub struct CreateAdmin {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn create(session: Session) -> laravel::Result<Page> {
    access::check(&session)?;

    Ok(inertia::render("Setup/Admin", props! {}))
}

pub async fn store(session: Session, auth: Auth<User>, Valid(form): Valid<CreateAdmin>) -> laravel::Result<Redirect> {
    access::check(&session)?;

    let locale = Locale::from_code(&lang::locale()).unwrap_or(Locale::En);
    let admin = actions::setup::create_admin(&form.name, &form.email, &form.password, locale)
        .await?
        .or_abort(404)?;

    session.flush();
    auth.login(&admin).await?;

    Ok(redirect!(journals::create))
}
