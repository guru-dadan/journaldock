use laravel::auth::Auth;
use laravel::cache;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::model::update;
use laravel::prelude::*;
use laravel::str;
use laravel::time::ToSpan;
use laravel::url;

use super::sessions;
use crate::models::User;

const SESSION_KEY: &str = "password_link";

#[laravel::input]
#[validate(anyone)]
pub struct ChangePassword {
    #[validate(required, password, confirmed)]
    password: Password,
}

/// Make a link that lets its holder choose a new password for the user, once, within 30 minutes.
pub async fn link(user: &User) -> laravel::Result<String> {
    let token = str::random(40);
    cache::put(&key(&token), user.id, 30.minutes()).await?;

    url::temporary_signed_route(show, 30.minutes(), &token)
}

/// Open the link, and keep its token out of the address of the page that follows.
pub async fn show(session: Session, Params(token): Params<String>) -> laravel::Result<Redirect> {
    laravel::abort_unless(cache::has(&key(&token)).await?, 403)?;
    session.regenerate()?;
    session.put(SESSION_KEY, token);

    Ok(redirect!(edit))
}

pub async fn edit(session: Session) -> laravel::Result<Page> {
    let id = cache::get::<u64>(&key(&token(&session)?)).await?.or_abort(403)?;
    let user = User::find_or_fail(id).await?;

    Ok(inertia::render("Auth/ResetPassword", props! { email => user.email }))
}

pub async fn update(
    session: Session,
    auth: Auth<User>,
    Valid(form): Valid<ChangePassword>,
) -> laravel::Result<Redirect> {
    // Taking the token out of the cache makes sure that it works only once...
    let id = cache::pull::<u64>(&key(&token(&session)?)).await?.or_abort(403)?;
    let mut user = User::find_or_fail(id).await?;
    update!(user {
        password: &form.password
    })
    .await?;
    session.forget(SESSION_KEY);

    // The new password ends this user's sessions. Ending this one now keeps the message below...
    if auth.user().await?.is_some_and(|current| current.id == user.id) {
        auth.logout().await?;
    }

    Ok(redirect!(sessions::create).with("status", lang::get!("The password has been changed. Sign in with it.")))
}

fn token(session: &Session) -> laravel::Result<String> {
    session.get(SESSION_KEY).or_abort(403)
}

fn key(token: &str) -> String {
    format!("password_link:{token}")
}
