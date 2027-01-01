use laravel::inertia::{self, Props, props};
use laravel::lang;
use laravel::prelude::*;

use crate::models::User;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        // Every page's props can be read in the browser, so only share what the layout shows...
        let user: Option<User> = request.user().await?;

        Ok(props! {
            locale => lang::locale(),
            userName => user.map(|user| user.name),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
