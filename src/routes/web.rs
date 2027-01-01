use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::ValidateSignature;
use laravel::prelude::*;

use crate::http::handlers::{dashboard, journals, passwords, public, sessions, setup};
use crate::http::middleware::ensure_setup_is_open;

pub fn routes(route: &mut Router) {
    route.get("/", public::home::show);
    route.get("/j/{journal:slug}", public::journals::show);

    route.prefix("/setup").middleware(ensure_setup_is_open).group(|route| {
        route.get("/open", setup::access::show).middleware(ValidateSignature);
        route.get("/", setup::language::edit);
        route.put("/", setup::language::update);
        route.get("/admin", setup::admin::create);
        route.post("/admin", setup::admin::store);
    });

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", sessions::create);
        route.post("/login", sessions::store);
    });

    route
        .get("/password/link/{token}", passwords::show)
        .middleware(ValidateSignature);
    route.get("/password", passwords::edit);
    route.put("/password", passwords::update);

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", sessions::destroy);
        route.get("/dashboard", dashboard::show);
        route.get("/dashboard/journals/create", journals::create);
        route.post("/dashboard/journals", journals::store);
        route.get("/dashboard/journals/{slug}", journals::show);
    });

    route.fallback(async || laravel::abort(404));
}
