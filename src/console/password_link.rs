use laravel::console::{Console, command};

use crate::http::handlers::passwords;
use crate::models::User;

/// The exit status when nobody has the email address. The launcher reads it.
const NO_SUCH_USER: u8 = 3;

/// Print a link that lets a user choose a new password.
#[command("password:link")]
async fn password_link(
    /// The user's email address.
    email: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let user = User::query()
        .filter(User::email.eq(email.trim().to_lowercase()))
        .first()
        .await?;

    let Some(user) = user else {
        console.error("No user has this email address.");
        return Ok(NO_SUCH_USER);
    };
    console.line(passwords::link(&user).await?);

    Ok(0)
}
