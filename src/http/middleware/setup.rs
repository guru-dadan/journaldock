use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::SiteSetting;

/// Hide the setup once the installation has an administrator.
#[middleware]
pub async fn ensure_setup_is_open(request: Request, next: Next) -> laravel::Result<Response> {
    let settings = SiteSetting::current().await?;
    laravel::abort_if(settings.setup_completed_at.is_some(), 404)?;

    Ok(next.run(request).await)
}
