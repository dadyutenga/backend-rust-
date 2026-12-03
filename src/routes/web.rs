use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{oauth_authorizations, oauth_metadata, registrations, sessions, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route
        .post("/register", registrations::store)
        .middleware(Throttle::per_minute(10).bucket("register"));
    route.post("/login", sessions::store);
    route.post("/logout", sessions::destroy).middleware(Authenticate);

    route.middleware(Authenticate).group(|route| {
        route.get("/oauth/authorize", oauth_authorizations::show);
        route.post("/oauth/authorize", oauth_authorizations::store);
    });

    route.get("/.well-known/oauth-authorization-server", oauth_metadata::show);

    route.fallback(async || laravel::abort(404));
}
