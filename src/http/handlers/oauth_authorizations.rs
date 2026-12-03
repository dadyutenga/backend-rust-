use laravel::db::Json as JsonColumn;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::json;
use url::Url;

use crate::config::oauth::OAuth;
use crate::models::{GrantType, OauthAuthorizationCode, OauthClient, User};
use crate::support::oauth_error::OAuthError;
use crate::support::tokens;

#[laravel::query]
pub struct AuthorizeParams {
    response_type: Option<String>,
    client_id: Option<String>,
    redirect_uri: Option<String>,
    scope: Option<String>,
    state: Option<String>,
    code_challenge: Option<String>,
    code_challenge_method: Option<String>,
}

#[laravel::input]
pub struct Decision {
    #[serde(default)]
    approve: bool,
}

struct AuthorizationRequest {
    client: OauthClient,
    redirect_uri: Url,
    scopes: Vec<String>,
    state: Option<String>,
    code_challenge: String,
}

enum Rejection {
    Display(OAuthError),
    Redirect(Box<RedirectError>),
}

struct RedirectError {
    to: Url,
    error: OAuthError,
    state: Option<String>,
}

impl IntoResponse for Rejection {
    fn into_response(self) -> Response {
        match self {
            Self::Display(error) => error.into_response(),
            Self::Redirect(redirect) => {
                let RedirectError { to, error, state } = *redirect;

                Redirect::to(callback(
                    to,
                    &[("error", error.code()), ("error_description", error.description())],
                    state,
                ))
                .into_response()
            }
        }
    }
}

pub async fn show(Authenticated(_user): Authenticated<User>, Query(params): Query<AuthorizeParams>) -> Response {
    match validate(params).await {
        Ok(request) => Json(json!({
            "client": { "name": request.client.name, "client_id": request.client.client_id },
            "scopes": request.scopes,
            "redirect_uri": request.redirect_uri.as_str(),
            "state": request.state,
        }))
        .into_response(),
        Err(rejection) => rejection.into_response(),
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Query(params): Query<AuthorizeParams>,
    request: Request,
) -> laravel::Result<Response> {
    let decision: Decision = request.parse()?;

    let authorization = match validate(params).await {
        Ok(authorization) => authorization,
        Err(rejection) => return Ok(rejection.into_response()),
    };

    if !decision.approve {
        let denied = OAuthError::new("access_denied", "The resource owner denied the request.");

        return Ok(Rejection::Redirect(Box::new(RedirectError {
            to: authorization.redirect_uri,
            error: denied,
            state: authorization.state,
        }))
        .into_response());
    }

    let code = tokens::generate();
    let ttl = laravel::config().section::<OAuth>().authorization_code_ttl;

    create!(OauthAuthorizationCode {
        code_hash: tokens::digest(&code),
        grant_id: laravel::str::uuid().to_string(),
        oauth_client_id: authorization.client.id,
        user_id: user.id,
        scopes: JsonColumn(authorization.scopes),
        redirect_uri: authorization.redirect_uri.as_str(),
        code_challenge: authorization.code_challenge,
        code_challenge_method: "S256",
        expires_at: laravel::now().plus(ttl.seconds()).timestamp(),
    })
    .await?;

    let location = callback(
        authorization.redirect_uri,
        &[("code", code.as_str())],
        authorization.state,
    );

    Ok(Redirect::to(location).into_response())
}

async fn validate(params: AuthorizeParams) -> Result<AuthorizationRequest, Rejection> {
    let client = find_client(params.client_id.as_deref()).await?;

    let redirect_uri = params
        .redirect_uri
        .as_deref()
        .filter(|uri| client.allows_redirect(uri))
        .and_then(|uri| Url::parse(uri).ok())
        .ok_or_else(|| {
            Rejection::Display(OAuthError::invalid_request(
                "The redirect_uri is missing or not registered for this client.",
            ))
        })?;

    let state = params.state.clone();

    let reject = |error: OAuthError| {
        Rejection::Redirect(Box::new(RedirectError {
            to: redirect_uri.clone(),
            error,
            state: state.clone(),
        }))
    };

    if params.response_type.as_deref() != Some("code") {
        return Err(reject(OAuthError::new(
            "unsupported_response_type",
            "Only the code response type is supported.",
        )));
    }

    if !client.allows_grant(GrantType::AuthorizationCode) {
        return Err(reject(OAuthError::unauthorized_client(
            "This client may not use the authorization_code grant.",
        )));
    }

    let code_challenge = params.code_challenge.clone().unwrap_or_default();

    let challenge_is_valid = code_challenge.len() == 43
        && code_challenge
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');

    if params.code_challenge_method.as_deref() != Some("S256") || !challenge_is_valid {
        return Err(reject(OAuthError::invalid_request(
            "A PKCE code_challenge with code_challenge_method=S256 is required.",
        )));
    }

    let scopes = crate::actions::oauth::requested_scopes(&client, params.scope.as_deref()).map_err(reject)?;

    Ok(AuthorizationRequest {
        client,
        redirect_uri,
        scopes,
        state,
        code_challenge,
    })
}

async fn find_client(client_id: Option<&str>) -> Result<OauthClient, Rejection> {
    let unknown = || Rejection::Display(OAuthError::invalid_request("The client_id is missing or unknown."));

    let client_id = client_id.ok_or_else(unknown)?;

    let client = OauthClient::first_where(OauthClient::client_id.eq(client_id))
        .await
        .map_err(|error| Rejection::Display(error.into()))?;

    client.filter(|client| !client.is_revoked()).ok_or_else(unknown)
}

fn callback(mut to: Url, pairs: &[(&str, &str)], state: Option<String>) -> String {
    {
        let mut query = to.query_pairs_mut();

        for (key, value) in pairs {
            query.append_pair(key, value);
        }

        if let Some(state) = state {
            query.append_pair("state", &state);
        }
    }

    to.into()
}
