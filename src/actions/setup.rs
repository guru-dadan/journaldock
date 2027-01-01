use laravel::db;
use laravel::hash::Password;
use laravel::model::{create, update};

use crate::models::{Locale, SiteSetting, User};

/// Create the first administrator and close the setup.
///
/// Returns `None` when someone else has already done so.
pub async fn create_admin(
    name: &str,
    email: &str,
    password: &Password,
    locale: Locale,
) -> laravel::Result<Option<User>> {
    db::transaction(async |_| {
        // The lock makes a second request wait here until the first one is saved...
        let mut settings = SiteSetting::query()
            .lock_for_update()
            .find_or_fail(SiteSetting::ID)
            .await?;

        if settings.setup_completed_at.is_some() {
            return Ok(None);
        }

        let admin = create!(User {
            name: name,
            email: email,
            password: password,
            is_admin: true,
            locale: locale,
        })
        .await?;

        update!(settings {
            locale: locale,
            setup_completed_at: laravel::now(),
        })
        .await?;

        Ok(Some(admin))
    })
    .await
}
