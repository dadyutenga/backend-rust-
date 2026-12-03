use laravel::http::NoContent;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::{audit, oauth};
use crate::http::middleware::Principal;
use crate::models::OauthAccessToken;

#[laravel::query]
pub struct TokenFilters {
    oauth_client_id: Option<i64>,
    user_id: Option<i64>,
    active: Option<bool>,
}

pub async fn index(Query(filters): Query<TokenFilters>) -> laravel::Result<Json<Paginator<OauthAccessToken>>> {
    let tokens = OauthAccessToken::query()
        .when_some(filters.oauth_client_id, |query, id| {
            query.filter(OauthAccessToken::oauth_client_id.eq(id))
        })
        .when_some(filters.user_id, |query, id| {
            query.filter(OauthAccessToken::user_id.eq(id))
        })
        .when_some(filters.active, |query, active| {
            let live =
                OauthAccessToken::revoked_at.is_null() & OauthAccessToken::expires_at.gt(laravel::now().timestamp());

            if active {
                query.filter(live)
            } else {
                query.filter(!live)
            }
        })
        .order_by(OauthAccessToken::id.desc())
        .paginate(25)
        .await?;

    Ok(Json(tokens))
}

/// Revokes the token's whole grant: its access tokens and the refresh token that could mint more.
pub async fn destroy(principal: Principal, token: OauthAccessToken, request: Request) -> laravel::Result<NoContent> {
    oauth::revoke_grant(&token.grant_id).await?;

    audit::record(
        &principal,
        &request,
        "oauth_token.revoked",
        "oauth_access_token",
        token.id,
        json!({ "oauth_client_id": token.oauth_client_id, "user_id": token.user_id }),
    )
    .await?;

    Ok(NoContent)
}
