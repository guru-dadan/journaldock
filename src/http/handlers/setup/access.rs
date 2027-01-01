use laravel::prelude::*;

use super::language;

const SESSION_KEY: &str = "setup_allowed";

/// Open the setup from the signed link that the panel or the command line made.
pub async fn show(session: Session) -> laravel::Result<Redirect> {
    session.regenerate()?;
    session.put(SESSION_KEY, true);

    Ok(redirect!(language::edit))
}

/// Refuse visitors who did not come from the signed link.
pub fn check(session: &Session) -> laravel::Result<()> {
    laravel::abort_unless(session.get(SESSION_KEY).unwrap_or(false), 403)
}
