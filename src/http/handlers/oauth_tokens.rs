use laravel::db;
use laravel::model::update;
use laravel::prelude::*;

use crate::actions::oauth::{self, Grant, IssuedTokens};
use crate::models::{GrantType, OauthAuthorizationCode, OauthClient, OauthRefreshToken};
use crate::support::oauth_error::OAuthError;
use crate::support::tokens;

#[laravel::input]
pub struct TokenRequest {
    grant_type: Option<String>,
    client_id: Option<String>,
    client_secret: Option<String>,
    scope: Option<String>,
    code: Option<String>,
    redirect_uri: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
}

pub async fn store(request: Request) -> Response {
    match issue(&request).await {
        Ok(issued) => Json(issued)
            .into_response()
            .with_header("cache-control", "no-store")
            .with_header("pragma", "no-cache"),
        Err(error) => error.into_response(),
    }
}

async fn issue(request: &Request) -> Result<IssuedTokens, OAuthError> {
    let input: TokenRequest = request
        .parse()
        .map_err(|_| OAuthError::invalid_request("The request body is malformed."))?;

    let client =
        oauth::authenticate_client(request, input.client_id.as_deref(), input.client_secret.as_deref()).await?;

    let grant_type = input
        .grant_type
        .as_deref()
        .ok_or_else(|| OAuthError::invalid_request("The grant_type parameter is required."))?;

    match grant_type {
        "client_credentials" => client_credentials(&client, &input).await,
        "authorization_code" => authorization_code(&client, &input).await,
        "refresh_token" => refresh_token(&client, &input).await,
        _ => Err(OAuthError::unsupported_grant_type()),
    }
}

async fn client_credentials(client: &OauthClient, input: &TokenRequest) -> Result<IssuedTokens, OAuthError> {
    if !client.is_confidential() || !client.allows_grant(GrantType::ClientCredentials) {
        return Err(OAuthError::unauthorized_client(
            "This client may not use the client_credentials grant.",
        ));
    }

    let scopes = oauth::requested_scopes(client, input.scope.as_deref())?;

    Ok(oauth::issue_tokens(client, &Grant::new(None, scopes)).await?)
}

async fn authorization_code(client: &OauthClient, input: &TokenRequest) -> Result<IssuedTokens, OAuthError> {
    if !client.allows_grant(GrantType::AuthorizationCode) {
        return Err(OAuthError::unauthorized_client(
            "This client may not use the authorization_code grant.",
        ));
    }

    let (Some(code), Some(redirect_uri), Some(verifier)) = (
        input.code.as_deref(),
        input.redirect_uri.as_deref(),
        input.code_verifier.as_deref(),
    ) else {
        return Err(OAuthError::invalid_request(
            "The code, redirect_uri, and code_verifier parameters are required.",
        ));
    };

    let invalid_code = || OAuthError::invalid_grant("The authorization code is invalid or has expired.");

    let record = OauthAuthorizationCode::first_where(OauthAuthorizationCode::code_hash.eq(tokens::digest(code)))
        .await?
        .filter(|record| record.oauth_client_id == client.id)
        .ok_or_else(invalid_code)?;

    if record.used_at.is_some() {
        oauth::revoke_grant(&record.grant_id).await?;

        return Err(invalid_code());
    }

    let verifier_is_valid = (43..=128).contains(&verifier.len())
        && tokens::equals(&tokens::pkce_challenge(verifier), &record.code_challenge);

    if record.is_expired() || record.redirect_uri != redirect_uri || !verifier_is_valid {
        return Err(invalid_code());
    }

    let grant = Grant {
        id: record.grant_id.clone(),
        user_id: Some(record.user_id),
        scopes: record.scopes.0.clone(),
    };

    let issued = db::transaction(async |_| {
        let consumed = update!(OauthAuthorizationCode::query()
            .filter(OauthAuthorizationCode::id.eq(record.id) & OauthAuthorizationCode::used_at.is_null())
            { used_at: laravel::now() })
        .await?;

        if consumed == 0 {
            return Ok(None);
        }

        Ok(Some(oauth::issue_tokens(client, &grant).await?))
    })
    .await?;

    match issued {
        Some(issued) => Ok(issued),
        None => {
            oauth::revoke_grant(&record.grant_id).await?;

            Err(invalid_code())
        }
    }
}

async fn refresh_token(client: &OauthClient, input: &TokenRequest) -> Result<IssuedTokens, OAuthError> {
    if !client.allows_grant(GrantType::RefreshToken) {
        return Err(OAuthError::unauthorized_client(
            "This client may not use the refresh_token grant.",
        ));
    }

    let presented = input
        .refresh_token
        .as_deref()
        .ok_or_else(|| OAuthError::invalid_request("The refresh_token parameter is required."))?;

    let invalid_token = || OAuthError::invalid_grant("The refresh token is invalid or has expired.");

    let record = OauthRefreshToken::first_where(OauthRefreshToken::token_hash.eq(tokens::digest(presented)))
        .await?
        .filter(|record| record.oauth_client_id == client.id)
        .ok_or_else(invalid_token)?;

    if record.revoked_at.is_some() {
        oauth::revoke_grant(&record.grant_id).await?;

        return Err(invalid_token());
    }

    if record.is_expired() {
        return Err(invalid_token());
    }

    let requested = tokens::parse_scopes(input.scope.as_deref().unwrap_or_default());

    let scopes = if requested.is_empty() {
        record.scopes.0.clone()
    } else if requested.iter().all(|scope| record.scopes.contains(scope)) {
        requested
    } else {
        return Err(OAuthError::invalid_scope());
    };

    let grant = Grant {
        id: record.grant_id.clone(),
        user_id: record.user_id,
        scopes,
    };

    let issued = db::transaction(async |_| {
        let rotated = update!(OauthRefreshToken::query()
            .filter(OauthRefreshToken::id.eq(record.id) & OauthRefreshToken::revoked_at.is_null())
            { revoked_at: laravel::now() })
        .await?;

        if rotated == 0 {
            return Ok(None);
        }

        Ok(Some(oauth::issue_tokens(client, &grant).await?))
    })
    .await?;

    match issued {
        Some(issued) => Ok(issued),
        None => {
            oauth::revoke_grant(&record.grant_id).await?;

            Err(invalid_token())
        }
    }
}
