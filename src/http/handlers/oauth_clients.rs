use laravel::db;
use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;
use serde_json::json;
use url::{Host, Url};

use crate::actions::{audit, oauth};
use crate::http::middleware::Principal;
use crate::models::{GrantType, OauthClient};
use crate::support::tokens;

#[laravel::input]
#[validate(anyone)]
pub struct ClientForm {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, min_items(1), distinct)]
    grant_types: Vec<GrantType>,
    #[serde(default)]
    #[validate(max_items(20), distinct, each(required, url, max_length(2048)))]
    redirect_uris: Vec<String>,
    #[serde(default)]
    #[validate(
        max_items(50),
        distinct,
        each(required, max_length(100), regex(r"\A[\x21\x23-\x5B\x5D-\x7E]+\z"))
    )]
    scopes: Vec<String>,
    #[validate(min_value(1), max_value(1_000_000))]
    rate_limit_per_minute: Option<i32>,
    /// Only read when creating: public clients, which have no secret, must say `false`.
    confidential: Option<bool>,
}

#[derive(Serialize)]
pub struct ClientWithSecret {
    #[serde(flatten)]
    client: OauthClient,
    #[serde(skip_serializing_if = "Option::is_none")]
    client_secret: Option<String>,
}

pub async fn index() -> laravel::Result<Json<Paginator<OauthClient>>> {
    let clients = OauthClient::query()
        .order_by(OauthClient::id.desc())
        .paginate(25)
        .await?;

    Ok(Json(clients))
}

pub async fn show(client: OauthClient) -> Json<OauthClient> {
    Json(client)
}

pub async fn store(principal: Principal, form: ValidRequest<ClientForm>) -> laravel::Result<Created<ClientWithSecret>> {
    check(&form)?;

    let secret = form.confidential.unwrap_or(true).then(tokens::generate);

    let client = create!(OauthClient {
        client_id: laravel::str::uuid().to_string(),
        name: &form.name,
        secret_hash: secret.as_deref().map(tokens::digest),
        redirect_uris: db::Json(form.redirect_uris.clone()),
        grant_types: db::Json(form.grant_types.clone()),
        scopes: db::Json(form.scopes.clone()),
        rate_limit_per_minute: form.rate_limit_per_minute,
        user_id: principal.user.as_ref().map(|user| user.id),
    })
    .await?;

    audit::record(
        &principal,
        form.request(),
        "oauth_client.created",
        "oauth_client",
        client.id,
        json!({ "client_id": client.client_id, "confidential": client.is_confidential() }),
    )
    .await?;

    Ok(Created(ClientWithSecret {
        client,
        client_secret: secret,
    }))
}

pub async fn update(
    principal: Principal,
    mut client: OauthClient,
    form: ValidRequest<ClientForm>,
) -> laravel::Result<Json<OauthClient>> {
    if client.is_revoked() {
        return Err(laravel::abort(409));
    }

    check(&form)?;

    update!(client {
        name: &form.name,
        redirect_uris: db::Json(form.redirect_uris.clone()),
        grant_types: db::Json(form.grant_types.clone()),
        scopes: db::Json(form.scopes.clone()),
        rate_limit_per_minute: form.rate_limit_per_minute,
    })
    .await?;

    audit::record(
        &principal,
        form.request(),
        "oauth_client.updated",
        "oauth_client",
        client.id,
        json!({ "client_id": client.client_id }),
    )
    .await?;

    Ok(Json(client))
}

/// Revokes the client and every token issued to it; the row stays so logs keep their reference.
pub async fn destroy(principal: Principal, mut client: OauthClient, request: Request) -> laravel::Result<NoContent> {
    if !client.is_revoked() {
        update!(client {
            revoked_at: laravel::now()
        })
        .await?;
        oauth::revoke_client(&client).await?;

        audit::record(
            &principal,
            &request,
            "oauth_client.revoked",
            "oauth_client",
            client.id,
            json!({ "client_id": client.client_id }),
        )
        .await?;
    }

    Ok(NoContent)
}

fn check(form: &ClientForm) -> laravel::Result<()> {
    let uses_redirects = form.grant_types.contains(&GrantType::AuthorizationCode);

    if uses_redirects && form.redirect_uris.is_empty() {
        invalid!(redirect_uris => "The authorization_code grant requires at least one redirect URI.");
    }

    for (index, uri) in form.redirect_uris.iter().enumerate() {
        if !is_acceptable_redirect(uri) {
            invalid!(
                format!("redirect_uris.{index}") => "Redirect URIs must use https (http only for localhost) and must not contain a fragment.",
            );
        }
    }

    Ok(())
}

fn is_acceptable_redirect(uri: &str) -> bool {
    let Ok(url) = Url::parse(uri) else {
        return false;
    };

    if url.fragment().is_some() || !url.username().is_empty() || url.password().is_some() {
        return false;
    }

    match url.scheme() {
        "https" => url.host().is_some(),
        "http" => match url.host() {
            Some(Host::Domain(domain)) => domain == "localhost",
            Some(Host::Ipv4(address)) => address.is_loopback(),
            Some(Host::Ipv6(address)) => address.is_loopback(),
            None => false,
        },
        _ => false,
    }
}
