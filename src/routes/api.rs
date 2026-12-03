use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{
    analytics_clients, analytics_endpoints, analytics_overviews, analytics_timelines, api_request_logs, audit_logs,
    oauth_access_tokens, oauth_client_secrets, oauth_clients, oauth_introspections, oauth_revocations, oauth_tokens,
    upstreams,
};
use crate::http::middleware::{gateway, require_admin};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route
        .prefix("/oauth")
        .middleware(Throttle::per_minute(60).bucket("oauth"))
        .group(|route| {
            route.post("/token", oauth_tokens::store);
            route.post("/revoke", oauth_revocations::store);
            route.post("/introspect", oauth_introspections::store);
        });

    route.prefix("/gateway").middleware(gateway).group(|route| {
        route.any("/{service}", upstreams::forward_root);
        route.any("/{service}/{*path}", upstreams::forward);
    });

    route
        .prefix("/admin")
        .middleware((gateway, require_admin))
        .group(|route| {
            route.get("/clients", oauth_clients::index);
            route.post("/clients", oauth_clients::store);
            route.get("/clients/{oauth_client}", oauth_clients::show);
            route.put("/clients/{oauth_client}", oauth_clients::update);
            route.delete("/clients/{oauth_client}", oauth_clients::destroy);
            route.post("/clients/{oauth_client}/secret", oauth_client_secrets::store);

            route.get("/tokens", oauth_access_tokens::index);
            route.delete("/tokens/{oauth_access_token}", oauth_access_tokens::destroy);

            route.get("/logs/requests", api_request_logs::index);
            route.get("/logs/audit", audit_logs::index);

            route.get("/analytics/overview", analytics_overviews::show);
            route.get("/analytics/timeline", analytics_timelines::index);
            route.get("/analytics/endpoints", analytics_endpoints::index);
            route.get("/analytics/clients", analytics_clients::index);
        });
}
