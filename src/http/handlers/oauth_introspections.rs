use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::oauth;
use crate::models::{OauthAccessToken, OauthClient, OauthRefreshToken};
use crate::support::oauth_error::OAuthError;
use crate::support::tokens;

#[laravel::input]
pub struct IntrospectionRequest {
    token: Option<String>,
    client_id: Option<String>,
    client_secret: Option<String>,
}

pub async fn store(request: Request) -> Response {
    match introspect(&request).await {
        Ok(body) => Json(body)
            .into_response()
            .with_header("cache-control", "no-store")
            .with_header("pragma", "no-cache"),
        Err(error) => error.into_response(),
    }
}

async fn introspect(request: &Request) -> Result<Value, OAuthError> {
    let input: IntrospectionRequest = request
        .parse()
        .map_err(|_| OAuthError::invalid_request("The request body is malformed."))?;

    let caller =
        oauth::authenticate_client(request, input.client_id.as_deref(), input.client_secret.as_deref()).await?;

    if !caller.is_confidential() {
        return Err(OAuthError::invalid_client());
    }

    let token = input
        .token
        .as_deref()
        .ok_or_else(|| OAuthError::invalid_request("The token parameter is required."))?;

    let hash = tokens::digest(token);

    if let Some(access) = OauthAccessToken::first_where(OauthAccessToken::token_hash.eq(&hash)).await? {
        return describe(&access, "access_token").await;
    }

    if let Some(refresh) = OauthRefreshToken::first_where(OauthRefreshToken::token_hash.eq(&hash)).await?
        && refresh.revoked_at.is_none()
        && !refresh.is_expired()
    {
        return Ok(json!({
            "active": true,
            "token_type": "refresh_token",
            "scope": tokens::join_scopes(&refresh.scopes),
            "exp": refresh.expires_at.as_second(),
        }));
    }

    Ok(json!({ "active": false }))
}

async fn describe(access: &OauthAccessToken, token_type: &str) -> Result<Value, OAuthError> {
    if !access.is_active() {
        return Ok(json!({ "active": false }));
    }

    let client = OauthClient::find(access.oauth_client_id).await?;

    Ok(json!({
        "active": true,
        "token_type": token_type,
        "scope": tokens::join_scopes(&access.scopes),
        "client_id": client.map(|client| client.client_id),
        "sub": access.user_id.map(|id| id.to_string()),
        "exp": access.expires_at.as_second(),
        "iat": access.created_at.as_second(),
    }))
}
