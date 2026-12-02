use laravel::console::{Console, command};
use laravel::db;
use laravel::model::create;
use serde_json::Value;

use crate::models::{GrantType, OauthClient};
use crate::support::tokens;

/// Create an OAuth client and print its credentials once.
#[command("oauth:client")]
pub async fn create_oauth_client(
    /// The client's display name.
    name: String,
    /// A grant the client may use: authorization_code, client_credentials or refresh_token.
    #[arg(long = "grant", default_values_t = ["client_credentials".to_owned()])]
    grants: Vec<String>,
    /// An allowed redirect URI, required for authorization_code clients.
    #[arg(long = "redirect-uri")]
    redirect_uris: Vec<String>,
    /// A scope the client may request.
    #[arg(long = "scope")]
    scopes: Vec<String>,
    /// Requests per minute, instead of the gateway default.
    #[arg(long)]
    rate_limit: Option<i32>,
    /// Create a public client without a secret.
    #[arg(long)]
    public: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let mut grant_types = Vec::new();

    for grant in &grants {
        match serde_json::from_value::<GrantType>(Value::String(grant.clone())) {
            Ok(grant) => grant_types.push(grant),
            Err(_) => {
                console.error(format!("Unknown grant `{grant}`."));

                return Ok(1);
            }
        }
    }

    if grant_types.contains(&GrantType::AuthorizationCode) && redirect_uris.is_empty() {
        console.error("The authorization_code grant needs at least one --redirect-uri.");

        return Ok(1);
    }

    let secret = (!public).then(tokens::generate);

    let client = create!(OauthClient {
        client_id: laravel::str::uuid().to_string(),
        name,
        secret_hash: secret.as_deref().map(tokens::digest),
        redirect_uris: db::Json(redirect_uris),
        grant_types: db::Json(grant_types),
        scopes: db::Json(tokens::parse_scopes(&scopes.join(" "))),
        rate_limit_per_minute: rate_limit,
    })
    .await?;

    console.line(format!("client_id: {}", client.client_id));

    match secret {
        Some(secret) => console.line(format!("client_secret: {secret}")),
        None => console.line("client_secret: (public client)"),
    }

    console.info("The secret cannot be shown again.");

    Ok(0)
}
