use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit;
use crate::http::middleware::Principal;
use crate::models::OauthClient;
use crate::support::tokens;

/// Issues a new secret for a confidential client; the old one stops working immediately.
pub async fn store(
    principal: Principal,
    mut client: OauthClient,
    request: Request,
) -> laravel::Result<Json<serde_json::Value>> {
    if client.is_revoked() || !client.is_confidential() {
        return Err(laravel::abort(409));
    }

    let secret = tokens::generate();

    update!(client {
        secret_hash: Some(tokens::digest(&secret))
    })
    .await?;

    audit::record(
        &principal,
        &request,
        "oauth_client.secret_rotated",
        "oauth_client",
        client.id,
        json!({ "client_id": client.client_id }),
    )
    .await?;

    Ok(Json(json!({ "client_id": client.client_id, "client_secret": secret })))
}
