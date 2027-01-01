use laravel::console::{Console, command};
use laravel::time::ToSpan;
use laravel::url;

use crate::http::handlers::setup::access;
use crate::models::SiteSetting;

/// Print a link that opens the setup for 30 minutes, or nothing when it is already done.
#[command("setup:link")]
async fn setup_link(console: &mut Console) -> laravel::Result<()> {
    if SiteSetting::current().await?.setup_completed_at.is_none() {
        console.line(url::temporary_signed_route(access::show, 30.minutes(), ())?);
    }

    Ok(())
}
