use laravel::db::DatabaseError;
use laravel::foundation::ApplicationBuilder;
use laravel::prelude::*;
use laravel::{Application, inertia, lang, model};

use crate::http::middleware::{HandleInertiaRequests, from_browser, localize};
use crate::models::{Locale, User};
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_errors(|errors, _| {
            errors.render(|error: &DatabaseError, request, _| database_unavailable(error, request));
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(localize).append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

/// Explain an outage of the database without using the database. Other errors keep their usual page.
fn database_unavailable(error: &DatabaseError, request: &Request) -> Option<Response> {
    let unreachable = matches!(
        error,
        DatabaseError::Io(_) | DatabaseError::Tls(_) | DatabaseError::PoolTimedOut | DatabaseError::PoolClosed
    );
    if !unreachable || request.wants_json() {
        return None;
    }

    let locale = from_browser(request).unwrap_or(Locale::En);
    lang::set_locale(locale.code());
    let page = view("errors.database", data! { locale => locale.code() });

    Some(
        (StatusCode::SERVICE_UNAVAILABLE, page)
            .into_response()
            .with_header("retry-after", "30"),
    )
}

pub fn create() -> Application {
    configure().create()
}
