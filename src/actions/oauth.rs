use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::db::{self, Json};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::oauth::OAuth;
use crate::models::{GrantType, OauthAccessToken, OauthClient, OauthRefreshToken};
use crate::support::oauth_error::OAuthError;
use crate::support::tokens;

#[derive(Debug, Serialize)]
pub struct IssuedTokens {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    pub scope: String,
}

pub struct Grant {
    pub id: String,
    pub user_id: Option<i64>,
    pub scopes: Vec<String>,
}

impl Grant {
    pub fn new(user_id: Option<i64>, scopes: Vec<String>) -> Self {
        Self {
            id: laravel::str::uuid().to_string(),
            user_id,
            scopes,
        }
    }
}

pub async fn issue_tokens(client: &OauthClient, grant: &Grant) -> laravel::Result<IssuedTokens> {
    let app_config = laravel::config();
    let config = app_config.section::<OAuth>();

    let access_token = tokens::generate();

    create!(OauthAccessToken {
        token_hash: tokens::digest(&access_token),
        grant_id: &grant.id,
        oauth_client_id: client.id,
        user_id: grant.user_id,
        scopes: Json(grant.scopes.clone()),
        expires_at: laravel::now().plus(config.access_token_ttl.seconds()).timestamp(),
    })
    .await?;

    let issues_refresh_token = grant.user_id.is_some() && client.allows_grant(GrantType::RefreshToken);

    let refresh_token = if issues_refresh_token {
        let refresh_token = tokens::generate();

        create!(OauthRefreshToken {
            token_hash: tokens::digest(&refresh_token),
            grant_id: &grant.id,
            oauth_client_id: client.id,
            user_id: grant.user_id,
            scopes: Json(grant.scopes.clone()),
            expires_at: laravel::now().plus(config.refresh_token_ttl.seconds()).timestamp(),
        })
        .await?;

        Some(refresh_token)
    } else {
        None
    };

    Ok(IssuedTokens {
        access_token,
        token_type: "Bearer",
        expires_in: config.access_token_ttl,
        refresh_token,
        scope: tokens::join_scopes(&grant.scopes),
    })
}

pub async fn revoke_grant(grant_id: &str) -> laravel::Result<()> {
    db::transaction(async |_| {
        update!(OauthAccessToken::query()
            .filter(OauthAccessToken::grant_id.eq(grant_id) & OauthAccessToken::revoked_at.is_null())
            { revoked_at: laravel::now() })
        .await?;

        update!(OauthRefreshToken::query()
            .filter(OauthRefreshToken::grant_id.eq(grant_id) & OauthRefreshToken::revoked_at.is_null())
            { revoked_at: laravel::now() })
        .await?;

        Ok(())
    })
    .await
}

pub async fn revoke_client(client: &OauthClient) -> laravel::Result<()> {
    db::transaction(async |_| {
        let now = laravel::now();

        update!(OauthAccessToken::query()
            .filter(OauthAccessToken::oauth_client_id.eq(client.id) & OauthAccessToken::revoked_at.is_null())
            { revoked_at: now.clone() })
        .await?;

        update!(OauthRefreshToken::query()
            .filter(OauthRefreshToken::oauth_client_id.eq(client.id) & OauthRefreshToken::revoked_at.is_null())
            { revoked_at: now })
        .await?;

        Ok(())
    })
    .await
}

pub async fn authenticate_client(
    request: &Request,
    body_client_id: Option<&str>,
    body_client_secret: Option<&str>,
) -> Result<OauthClient, OAuthError> {
    let (client_id, secret) = match basic_credentials(request) {
        Some((client_id, secret)) => (Some(client_id), Some(secret)),
        None => (body_client_id.map(str::to_owned), body_client_secret.map(str::to_owned)),
    };

    let client_id = client_id.ok_or_else(OAuthError::invalid_client)?;

    let client = OauthClient::first_where(OauthClient::client_id.eq(client_id))
        .await?
        .filter(|client| !client.is_revoked())
        .ok_or_else(OAuthError::invalid_client)?;

    match (client.is_confidential(), secret) {
        (true, Some(secret)) if client.secret_matches(&secret) => Ok(client),
        (false, None) => Ok(client),
        _ => Err(OAuthError::invalid_client()),
    }
}

fn basic_credentials(request: &Request) -> Option<(String, String)> {
    let header = request.header("authorization")?;
    let (scheme, encoded) = header.split_once(' ')?;

    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }

    let decoded = String::from_utf8(STANDARD.decode(encoded.trim()).ok()?).ok()?;
    let (client_id, secret) = decoded.split_once(':')?;

    Some((client_id.to_owned(), secret.to_owned()))
}

pub fn requested_scopes(client: &OauthClient, scope: Option<&str>) -> Result<Vec<String>, OAuthError> {
    let requested = tokens::parse_scopes(scope.unwrap_or_default());

    if requested.is_empty() {
        return Ok(client.scopes.0.clone());
    }

    if !client.allows_scopes(&requested) {
        return Err(OAuthError::invalid_scope());
    }

    Ok(requested)
}
