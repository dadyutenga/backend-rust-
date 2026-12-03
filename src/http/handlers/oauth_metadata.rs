use laravel::prelude::*;
use serde_json::{Value, json};

use crate::config::oauth::OAuth;

pub async fn show(request: Request) -> Json<Value> {
    let issuer = laravel::config()
        .section::<OAuth>()
        .issuer
        .clone()
        .unwrap_or_else(|| request.origin());

    Json(json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{issuer}/oauth/authorize"),
        "token_endpoint": format!("{issuer}/api/oauth/token"),
        "revocation_endpoint": format!("{issuer}/api/oauth/revoke"),
        "introspection_endpoint": format!("{issuer}/api/oauth/introspect"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "client_credentials", "refresh_token"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post", "none"],
        "code_challenge_methods_supported": ["S256"],
    }))
}
