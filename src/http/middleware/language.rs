use laravel::http::{Next, middleware};
use laravel::lang;
use laravel::prelude::*;

use crate::models::{Locale, SiteSetting, User};

/// Where a visitor's language choice is kept until they have an account.
pub const SESSION_KEY: &str = "locale";

/// Use the language of the user's account, of this visit, of the browser, or of the site.
#[middleware]
pub async fn localize(request: Request, next: Next) -> laravel::Result<Response> {
    let locale = match chosen(&request).await? {
        Some(locale) => locale,
        None => match from_browser(&request) {
            Some(locale) => locale,
            None => SiteSetting::current().await?.locale,
        },
    };
    lang::set_locale(locale.code());
    laravel::view::share("locale", locale.code());

    Ok(next.run(request).await)
}

async fn chosen(request: &Request) -> laravel::Result<Option<Locale>> {
    let user: Option<User> = request.user().await?;
    if let Some(locale) = user.and_then(|user| user.locale) {
        return Ok(Some(locale));
    }

    Ok(request.session()?.get(SESSION_KEY))
}

/// The first supported language in `Accept-Language`, which browsers sort by preference.
pub fn from_browser(request: &Request) -> Option<Locale> {
    request
        .headers()
        .get("accept-language")?
        .to_str()
        .ok()?
        .split(',')
        .filter_map(|language| language.trim().get(..2))
        .find_map(|code| Locale::from_code(&code.to_ascii_lowercase()))
}
