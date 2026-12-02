use app::models::{FACTORY_SECRET, OauthClient, User};
use app::support::tokens;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use url::Url;

const REDIRECT_URI: &str = "https://app.example.com/callback";
const REDIRECT_URI_ENCODED: &str = "https%3A%2F%2Fapp.example.com%2Fcallback";
const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";

fn basic(client: &OauthClient, secret: &str) -> String {
    use base64::Engine;

    let credentials = base64::engine::general_purpose::STANDARD.encode(format!("{}:{secret}", client.client_id));

    format!("Basic {credentials}")
}

async fn token(app: &Application, form: &[(&str, &str)]) -> TestResponse {
    app.post("/api/oauth/token").form(form.to_vec()).await
}

fn authorize_url(client: &OauthClient, extra: &str) -> String {
    let challenge = tokens::pkce_challenge(VERIFIER);

    format!(
        "/oauth/authorize?response_type=code&client_id={}&redirect_uri={REDIRECT_URI_ENCODED}\
         &scope=read&state=xyz&code_challenge={challenge}&code_challenge_method=S256{extra}",
        client.client_id
    )
}

async fn obtain_code(app: &Application, client: &OauthClient, user: &User) -> String {
    let response = app
        .post(authorize_url(client, ""))
        .form([("approve", "1")])
        .acting_as(user)
        .await;

    response.assert_redirect();

    let location = Url::parse(response.header("location").unwrap()).unwrap();
    let pairs: std::collections::HashMap<_, _> = location.query_pairs().into_owned().collect();

    assert_eq!(pairs.get("state").map(String::as_str), Some("xyz"));

    pairs.get("code").cloned().expect("an authorization code")
}

async fn exchange(app: &Application, client: &OauthClient, code: &str, verifier: &str) -> TestResponse {
    token(
        app,
        &[
            ("grant_type", "authorization_code"),
            ("client_id", &client.client_id),
            ("client_secret", FACTORY_SECRET),
            ("code", code),
            ("redirect_uri", REDIRECT_URI),
            ("code_verifier", verifier),
        ],
    )
    .await
}

#[laravel::test]
async fn client_credentials_issue_an_access_token(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;

    let response = app
        .post("/api/oauth/token")
        .header("authorization", basic(&client, FACTORY_SECRET))
        .form([("grant_type", "client_credentials"), ("scope", "read")])
        .await;

    response
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("token_type", "Bearer")
        .assert_json_path("scope", "read")
        .assert_json_missing_path("refresh_token");

    let access_token = response.json()["access_token"].as_str().unwrap().to_owned();

    app.assert_database_has(
        "oauth_access_tokens",
        json!({ "token_hash": tokens::digest(&access_token), "oauth_client_id": client.id }),
    )
    .await;
    app.assert_database_missing("oauth_access_tokens", json!({ "token_hash": access_token }))
        .await;

    Ok(())
}

#[laravel::test]
async fn client_credentials_default_to_the_clients_scopes(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;

    token(
        &app,
        &[
            ("grant_type", "client_credentials"),
            ("client_id", &client.client_id),
            ("client_secret", FACTORY_SECRET),
        ],
    )
    .await
    .assert_ok()
    .assert_json_path("scope", "read write");

    Ok(())
}

#[laravel::test]
async fn a_wrong_client_secret_is_rejected(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;

    token(
        &app,
        &[
            ("grant_type", "client_credentials"),
            ("client_id", &client.client_id),
            ("client_secret", "wrong"),
        ],
    )
    .await
    .assert_unauthorized()
    .assert_json_path("error", "invalid_client");

    Ok(())
}

#[laravel::test]
async fn revoked_clients_cannot_obtain_tokens(app: Application) -> laravel::Result<()> {
    let client = create!(OauthClient::factory() { revoked_at: laravel::now() }).await?;

    token(
        &app,
        &[
            ("grant_type", "client_credentials"),
            ("client_id", &client.client_id),
            ("client_secret", FACTORY_SECRET),
        ],
    )
    .await
    .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn scopes_beyond_the_clients_allowance_are_rejected(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;

    token(
        &app,
        &[
            ("grant_type", "client_credentials"),
            ("client_id", &client.client_id),
            ("client_secret", FACTORY_SECRET),
            ("scope", "read admin"),
        ],
    )
    .await
    .assert_bad_request()
    .assert_json_path("error", "invalid_scope");

    Ok(())
}

#[laravel::test]
async fn public_clients_cannot_use_client_credentials(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().public().create().await?;

    token(
        &app,
        &[("grant_type", "client_credentials"), ("client_id", &client.client_id)],
    )
    .await
    .assert_bad_request()
    .assert_json_path("error", "unauthorized_client");

    Ok(())
}

#[laravel::test]
async fn unknown_grant_types_are_rejected(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;

    token(
        &app,
        &[
            ("grant_type", "password"),
            ("client_id", &client.client_id),
            ("client_secret", FACTORY_SECRET),
        ],
    )
    .await
    .assert_bad_request()
    .assert_json_path("error", "unsupported_grant_type");

    Ok(())
}

#[laravel::test]
async fn the_authorization_code_flow_issues_tokens_and_rotates_refresh_tokens(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;
    let user = User::factory().create().await?;

    app.get(authorize_url(&client, ""))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("client.client_id", client.client_id.as_str())
        .assert_json_path("scopes.0", "read");

    let code = obtain_code(&app, &client, &user).await;

    let response = exchange(&app, &client, &code, VERIFIER).await;

    response.assert_ok().assert_json_path("scope", "read");

    let refresh_token = response.json()["refresh_token"].as_str().unwrap().to_owned();

    let rotated = token(
        &app,
        &[
            ("grant_type", "refresh_token"),
            ("client_id", &client.client_id),
            ("client_secret", FACTORY_SECRET),
            ("refresh_token", &refresh_token),
        ],
    )
    .await;

    rotated.assert_ok();

    assert_ne!(rotated.json()["refresh_token"].as_str().unwrap(), refresh_token);

    Ok(())
}

#[laravel::test]
async fn a_replayed_authorization_code_revokes_the_tokens_it_produced(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;
    let user = User::factory().create().await?;

    let code = obtain_code(&app, &client, &user).await;

    let first = exchange(&app, &client, &code, VERIFIER).await;
    first.assert_ok();

    exchange(&app, &client, &code, VERIFIER)
        .await
        .assert_bad_request()
        .assert_json_path("error", "invalid_grant");

    app.post("/api/oauth/introspect")
        .header("authorization", basic(&client, FACTORY_SECRET))
        .form([("token", first.json()["access_token"].as_str().unwrap())])
        .await
        .assert_ok()
        .assert_json_path("active", false);

    Ok(())
}

#[laravel::test]
async fn a_wrong_pkce_verifier_is_rejected(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;
    let user = User::factory().create().await?;

    let code = obtain_code(&app, &client, &user).await;

    exchange(
        &app,
        &client,
        &code,
        "an-incorrect-verifier-that-is-long-enough-to-pass-length-checks",
    )
    .await
    .assert_bad_request()
    .assert_json_path("error", "invalid_grant");

    Ok(())
}

#[laravel::test]
async fn authorization_requires_pkce(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;
    let user = User::factory().create().await?;

    let url = format!(
        "/oauth/authorize?response_type=code&client_id={}&redirect_uri={REDIRECT_URI_ENCODED}",
        client.client_id
    );

    let response = app.get(&url).acting_as(&user).await;

    response.assert_redirect_contains("error=invalid_request");

    Ok(())
}

#[laravel::test]
async fn unregistered_redirect_uris_are_never_redirected_to(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;
    let user = User::factory().create().await?;

    let url = authorize_url(&client, "").replace(REDIRECT_URI_ENCODED, "https%3A%2F%2Fevil.example.com");

    app.get(&url)
        .acting_as(&user)
        .await
        .assert_bad_request()
        .assert_json_path("error", "invalid_request");

    Ok(())
}

#[laravel::test]
async fn denying_consent_redirects_with_access_denied(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;
    let user = User::factory().create().await?;

    app.post(authorize_url(&client, ""))
        .form([("approve", "0")])
        .acting_as(&user)
        .await
        .assert_redirect_contains("error=access_denied")
        .assert_redirect_contains("state=xyz");

    app.assert_database_empty("oauth_authorization_codes").await;

    Ok(())
}

#[laravel::test]
async fn authorization_requires_a_logged_in_user(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;

    app.get(authorize_url(&client, ""))
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn reusing_a_rotated_refresh_token_revokes_the_whole_grant(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;
    let user = User::factory().create().await?;

    let code = obtain_code(&app, &client, &user).await;
    let issued = exchange(&app, &client, &code, VERIFIER).await;
    let original = issued.json()["refresh_token"].as_str().unwrap().to_owned();

    let refresh = |refresh_token: String| {
        let app = &app;
        let client_id = client.client_id.clone();

        async move {
            token(
                app,
                &[
                    ("grant_type", "refresh_token"),
                    ("client_id", &client_id),
                    ("client_secret", FACTORY_SECRET),
                    ("refresh_token", &refresh_token),
                ],
            )
            .await
        }
    };

    let rotated = refresh(original.clone()).await;
    rotated.assert_ok();

    refresh(original)
        .await
        .assert_bad_request()
        .assert_json_path("error", "invalid_grant");

    refresh(rotated.json()["refresh_token"].as_str().unwrap().to_owned())
        .await
        .assert_bad_request();

    Ok(())
}

#[laravel::test]
async fn refresh_tokens_cannot_widen_their_scope(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;
    let user = User::factory().create().await?;

    let code = obtain_code(&app, &client, &user).await;
    let issued = exchange(&app, &client, &code, VERIFIER).await;

    token(
        &app,
        &[
            ("grant_type", "refresh_token"),
            ("client_id", &client.client_id),
            ("client_secret", FACTORY_SECRET),
            ("refresh_token", issued.json()["refresh_token"].as_str().unwrap()),
            ("scope", "read write"),
        ],
    )
    .await
    .assert_bad_request()
    .assert_json_path("error", "invalid_scope");

    Ok(())
}

#[laravel::test]
async fn tokens_can_be_introspected_and_revoked(app: Application) -> laravel::Result<()> {
    let client = OauthClient::factory().create().await?;

    let issued = token(
        &app,
        &[
            ("grant_type", "client_credentials"),
            ("client_id", &client.client_id),
            ("client_secret", FACTORY_SECRET),
            ("scope", "read"),
        ],
    )
    .await;

    let access_token = issued.json()["access_token"].as_str().unwrap().to_owned();
    let auth = basic(&client, FACTORY_SECRET);

    app.post("/api/oauth/introspect")
        .header("authorization", auth.clone())
        .form([("token", access_token.as_str())])
        .await
        .assert_ok()
        .assert_json_path("active", true)
        .assert_json_path("scope", "read")
        .assert_json_path("client_id", client.client_id.as_str());

    app.post("/api/oauth/revoke")
        .header("authorization", auth.clone())
        .form([("token", access_token.as_str())])
        .await
        .assert_no_content();

    app.post("/api/oauth/introspect")
        .header("authorization", auth)
        .form([("token", access_token.as_str())])
        .await
        .assert_json_path("active", false);

    Ok(())
}

#[laravel::test]
async fn a_client_cannot_revoke_another_clients_token(app: Application) -> laravel::Result<()> {
    let owner = OauthClient::factory().create().await?;
    let other = OauthClient::factory().create().await?;

    let issued = token(
        &app,
        &[
            ("grant_type", "client_credentials"),
            ("client_id", &owner.client_id),
            ("client_secret", FACTORY_SECRET),
        ],
    )
    .await;

    let access_token = issued.json()["access_token"].as_str().unwrap().to_owned();

    app.post("/api/oauth/revoke")
        .header("authorization", basic(&other, FACTORY_SECRET))
        .form([("token", access_token.as_str())])
        .await
        .assert_no_content();

    app.post("/api/oauth/introspect")
        .header("authorization", basic(&owner, FACTORY_SECRET))
        .form([("token", access_token.as_str())])
        .await
        .assert_json_path("active", true);

    Ok(())
}

#[laravel::test]
async fn the_authorization_server_publishes_its_metadata(app: Application) {
    app.get("/.well-known/oauth-authorization-server")
        .await
        .assert_ok()
        .assert_json_path("code_challenge_methods_supported.0", "S256")
        .assert_json_path_where("token_endpoint", |url: String| url.ends_with("/api/oauth/token"));
}
