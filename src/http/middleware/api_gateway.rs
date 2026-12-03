use std::time::Instant;

use laravel::auth::Authorizable;
use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::request::Parts;
use laravel::http::{Next, middleware};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit, Quota};
use laravel::time::Dates;
use serde_json::json;

use crate::config::gateway::Gateway;
use crate::models::{AdminPolicy, ApiRequestLog, OauthAccessToken, OauthClient, User};
use crate::support::tokens;

#[derive(Clone)]
pub struct Principal {
    pub token: OauthAccessToken,
    pub client: OauthClient,
    pub user: Option<User>,
}

impl Principal {
    pub fn has_scope(&self, scope: &str) -> bool {
        self.token.has_scope(scope)
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Principal {
    type Rejection = laravel::Error;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> laravel::Result<Self> {
        parts
            .extensions
            .get::<Self>()
            .cloned()
            .ok_or_else(|| laravel::abort(401))
    }
}

#[derive(Clone, Copy)]
pub struct GatewayError(pub &'static str);

struct RequestMeta {
    id: Option<String>,
    method: String,
    path: String,
    ip: String,
    user_agent: Option<String>,
}

#[middleware]
pub async fn gateway(mut request: Request, next: Next) -> laravel::Result<Response> {
    let started = Instant::now();
    let meta = RequestMeta::capture(&request);

    let mut identity = None;

    let response = match authenticate(&request).await? {
        Err(rejection) => rejection,
        Ok(principal) => {
            identity = Some((principal.client.id, principal.user.as_ref().map(|user| user.id)));

            match throttle(&principal).await? {
                Err(rejection) => rejection,
                Ok(quota) => {
                    request.extensions_mut().insert(principal);

                    next.run(request).await.with_headers([
                        ("x-ratelimit-limit", quota.limit().to_string()),
                        ("x-ratelimit-remaining", quota.remaining().to_string()),
                    ])
                }
            }
        }
    };

    let status = response.status().as_u16();
    let error = response.extensions().get::<GatewayError>().map(|error| error.0);

    record(&meta, status, error, identity, started).await;

    Ok(response)
}

#[middleware]
pub async fn require_admin(principal: Principal, request: Request, next: Next) -> laravel::Result<Response> {
    let is_admin = match &principal.user {
        Some(user) => user.can(AdminPolicy::manage_oauth, ()).await?,
        None => false,
    };

    if !principal.has_scope("admin") || !is_admin {
        return Ok(insufficient_scope("admin"));
    }

    Ok(next.run(request).await)
}

pub fn insufficient_scope(scope: &str) -> Response {
    reject(
        StatusCode::FORBIDDEN,
        "insufficient_scope",
        "The access token does not grant the scope this resource requires.",
        Some(format!("Bearer error=\"insufficient_scope\", scope=\"{scope}\"")),
    )
}

pub fn reject(status: StatusCode, code: &'static str, description: &str, challenge: Option<String>) -> Response {
    let mut response = (status, Json(json!({ "error": code, "error_description": description })))
        .into_response()
        .with_header("cache-control", "no-store");

    if let Some(challenge) = challenge {
        response = response.with_header("www-authenticate", challenge);
    }

    response.extensions_mut().insert(GatewayError(code));

    response
}

async fn authenticate(request: &Request) -> laravel::Result<Result<Principal, Response>> {
    let Some(presented) = request.bearer_token() else {
        return Ok(Err(reject(
            StatusCode::UNAUTHORIZED,
            "invalid_request",
            "A bearer access token is required.",
            Some("Bearer".to_owned()),
        )));
    };

    let invalid = || {
        reject(
            StatusCode::UNAUTHORIZED,
            "invalid_token",
            "The access token is invalid, expired, or revoked.",
            Some("Bearer error=\"invalid_token\"".to_owned()),
        )
    };

    let token = OauthAccessToken::first_where(OauthAccessToken::token_hash.eq(tokens::digest(presented)))
        .await?
        .filter(OauthAccessToken::is_active);

    let Some(token) = token else {
        return Ok(Err(invalid()));
    };

    let client = OauthClient::find(token.oauth_client_id)
        .await?
        .filter(|client| !client.is_revoked());

    let Some(client) = client else {
        return Ok(Err(invalid()));
    };

    let user = match token.user_id {
        Some(id) => match User::find(id).await? {
            Some(user) => Some(user),
            None => return Ok(Err(invalid())),
        },
        None => None,
    };

    touch(&token).await;

    Ok(Ok(Principal { token, client, user }))
}

async fn touch(token: &OauthAccessToken) {
    let is_stale = token
        .last_used_at
        .as_ref()
        .is_none_or(|last_used| last_used.plus(1.minute()).is_past());

    if !is_stale {
        return;
    }

    let result = update!(OauthAccessToken::query().filter(OauthAccessToken::id.eq(token.id)) {
        last_used_at: laravel::now(),
    })
    .await;

    if let Err(error) = result {
        tracing::warn!(%error, "failed to record token usage");
    }
}

async fn throttle(principal: &Principal) -> laravel::Result<Result<Quota, Response>> {
    let default = laravel::config().section::<Gateway>().default_rate_limit_per_minute;

    let per_minute = principal
        .client
        .rate_limit_per_minute
        .and_then(|limit| u32::try_from(limit).ok())
        .unwrap_or(default);

    let key = format!("gateway:client:{}", principal.client.id);

    match rate_limit::attempt(&key, Limit::per_minute(per_minute)).await? {
        Ok(quota) => Ok(Ok(quota)),
        Err(exceeded) => {
            let retry_after = exceeded.retry_after().as_secs().max(1);

            let response = reject(
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "The client has exceeded its request quota.",
                None,
            )
            .with_headers([
                ("retry-after", retry_after.to_string()),
                ("x-ratelimit-limit", per_minute.to_string()),
                ("x-ratelimit-remaining", "0".to_owned()),
            ]);

            Ok(Err(response))
        }
    }
}

async fn record(
    meta: &RequestMeta,
    status: u16,
    error: Option<&'static str>,
    identity: Option<(i64, Option<i64>)>,
    started: Instant,
) {
    let (client_id, user_id) = identity.map_or((None, None), |(client, user)| (Some(client), user));

    let duration_ms = i32::try_from(started.elapsed().as_millis()).unwrap_or(i32::MAX);

    let result = create!(ApiRequestLog {
        request_id: meta.id.clone(),
        oauth_client_id: client_id,
        user_id,
        method: &meta.method,
        path: &meta.path,
        status: status as i16,
        duration_ms,
        ip_address: Some(meta.ip.clone()),
        user_agent: meta.user_agent.clone(),
        error: error.map(str::to_owned),
        created_at: laravel::now(),
    })
    .await;

    if let Err(error) = result {
        tracing::error!(%error, "failed to record API request log");
    }
}

impl RequestMeta {
    fn capture(request: &Request) -> Self {
        Self {
            id: request.id().map(str::to_owned),
            method: request.method().to_string(),
            path: truncate(request.path(), 255),
            ip: request.ip().to_string(),
            user_agent: request.header("user-agent").map(|agent| truncate(agent, 512)),
        }
    }
}

fn truncate(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}
