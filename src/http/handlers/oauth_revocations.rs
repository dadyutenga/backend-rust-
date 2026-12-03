use laravel::http::NoContent;
use laravel::prelude::*;

use crate::actions::oauth;
use crate::models::{OauthAccessToken, OauthRefreshToken};
use crate::support::oauth_error::OAuthError;
use crate::support::tokens;

#[laravel::input]
pub struct RevocationRequest {
    token: Option<String>,
    client_id: Option<String>,
    client_secret: Option<String>,
}

pub async fn store(request: Request) -> Response {
    match revoke(&request).await {
        Ok(()) => NoContent.into_response(),
        Err(error) => error.into_response(),
    }
}

async fn revoke(request: &Request) -> Result<(), OAuthError> {
    let input: RevocationRequest = request
        .parse()
        .map_err(|_| OAuthError::invalid_request("The request body is malformed."))?;

    let client =
        oauth::authenticate_client(request, input.client_id.as_deref(), input.client_secret.as_deref()).await?;

    let token = input
        .token
        .as_deref()
        .ok_or_else(|| OAuthError::invalid_request("The token parameter is required."))?;

    let hash = tokens::digest(token);

    let access = OauthAccessToken::first_where(OauthAccessToken::token_hash.eq(&hash)).await?;
    let refresh = OauthRefreshToken::first_where(OauthRefreshToken::token_hash.eq(&hash)).await?;

    let grant_id = access
        .filter(|token| token.oauth_client_id == client.id)
        .map(|token| token.grant_id)
        .or_else(|| {
            refresh
                .filter(|token| token.oauth_client_id == client.id)
                .map(|token| token.grant_id)
        });

    if let Some(grant_id) = grant_id {
        oauth::revoke_grant(&grant_id).await?;
    }

    Ok(())
}
