use app::actions::oauth::{Grant, issue_tokens};
use app::models::{ApiRequestLog, AuditLog, OauthAccessToken, OauthClient, OauthRefreshToken, User};
use app::support::tokens;
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn token_for(client: &OauthClient, user: Option<&User>, scopes: &[&str]) -> laravel::Result<String> {
    let scopes = scopes.iter().map(|scope| (*scope).to_owned()).collect();

    Ok(issue_tokens(client, &Grant::new(user.map(|user| user.id), scopes))
        .await?
        .access_token)
}

async fn client_with_scopes(scopes: &[&str]) -> laravel::Result<OauthClient> {
    let scopes: Vec<String> = scopes.iter().map(|scope| (*scope).to_owned()).collect();

    create!(OauthClient::factory() { scopes: Json(scopes) }).await
}

async fn admin_token() -> laravel::Result<String> {
    let admin = User::factory().admin().create().await?;
    let client = client_with_scopes(&["admin"]).await?;

    token_for(&client, Some(&admin), &["admin"]).await
}

fn client_payload() -> serde_json::Value {
    json!({
        "name": "Reporting",
        "grant_types": ["client_credentials"],
        "scopes": ["reports:read"],
        "rate_limit_per_minute": 120,
    })
}

#[laravel::test]
async fn admin_routes_require_an_admin_token(app: Application) -> laravel::Result<()> {
    app.get("/api/admin/clients").await.assert_unauthorized();

    let client = client_with_scopes(&["admin", "read"]).await?;
    let member = User::factory().create().await?;
    let admin = User::factory().admin().create().await?;

    // An admin scope held by a non-admin user.
    let token = token_for(&client, Some(&member), &["admin"]).await?;
    app.get("/api/admin/clients")
        .token(&token)
        .await
        .assert_forbidden()
        .assert_json_path("error", "insufficient_scope");

    // An admin user whose token lacks the admin scope.
    let token = token_for(&client, Some(&admin), &["read"]).await?;
    app.get("/api/admin/clients").token(&token).await.assert_forbidden();

    // A machine token has no user to hold administrator rights.
    let token = token_for(&client, None, &["admin"]).await?;
    app.get("/api/admin/clients").token(&token).await.assert_forbidden();

    let token = token_for(&client, Some(&admin), &["admin"]).await?;
    app.get("/api/admin/clients").token(&token).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn creating_a_client_reveals_its_secret_once(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;

    let created = app
        .post("/api/admin/clients")
        .token(&token)
        .json(client_payload())
        .await
        .assert_created()
        .assert_json_path("name", "Reporting")
        .assert_json_path("rate_limit_per_minute", 120)
        .assert_json_missing_path("secret_hash")
        .json();

    let secret = created["client_secret"]
        .as_str()
        .expect("secret is returned on creation")
        .to_owned();
    let id = created["id"].as_i64().expect("id");

    let stored = OauthClient::find(id).await?.expect("client stored");
    assert!(stored.secret_matches(&secret));
    assert_ne!(stored.secret_hash.as_deref(), Some(secret.as_str()));

    app.get(format!("/api/admin/clients/{id}"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("client_id", stored.client_id.clone())
        .assert_json_missing_path("client_secret")
        .assert_json_missing_path("secret_hash");

    app.assert_database_has(
        "audit_logs",
        json!({ "action": "oauth_client.created", "subject_id": id.to_string() }),
    )
    .await;

    // The new client can authenticate with the secret it was given.
    app.post("/api/oauth/token")
        .form(json!({
            "grant_type": "client_credentials",
            "client_id": stored.client_id,
            "client_secret": secret,
            "scope": "reports:read",
        }))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn public_clients_are_created_without_a_secret(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;

    app.post("/api/admin/clients")
        .token(&token)
        .json(json!({
            "name": "Mobile app",
            "grant_types": ["authorization_code", "refresh_token"],
            "redirect_uris": ["https://app.example.com/callback", "http://localhost:3000/callback"],
            "confidential": false,
        }))
        .await
        .assert_created()
        .assert_json_missing_path("client_secret");

    app.assert_database_has("oauth_clients", json!({ "name": "Mobile app", "secret_hash": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn invalid_clients_are_rejected(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;

    let attempt = async |body: serde_json::Value| app.post("/api/admin/clients").token(&token).json(body).await;

    attempt(json!({ "name": "x", "grant_types": ["password"] }))
        .await
        .assert_unprocessable();
    attempt(json!({ "name": "x", "grant_types": [] }))
        .await
        .assert_unprocessable();
    attempt(json!({ "name": "", "grant_types": ["client_credentials"] }))
        .await
        .assert_unprocessable();
    attempt(json!({ "name": "x", "grant_types": ["authorization_code"] }))
        .await
        .assert_unprocessable();
    attempt(json!({ "name": "x", "grant_types": ["authorization_code"], "redirect_uris": ["http://evil.example/cb"] }))
        .await
        .assert_unprocessable();
    attempt(
        json!({ "name": "x", "grant_types": ["authorization_code"], "redirect_uris": ["https://app.example/cb#frag"] }),
    )
    .await
    .assert_unprocessable();
    attempt(json!({ "name": "x", "grant_types": ["client_credentials"], "scopes": ["has space"] }))
        .await
        .assert_unprocessable();
    attempt(json!({ "name": "x", "grant_types": ["client_credentials"], "rate_limit_per_minute": 0 }))
        .await
        .assert_unprocessable();

    app.assert_database_missing("oauth_clients", json!({ "name": "x" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn clients_can_be_updated(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;
    let client = client_with_scopes(&["read"]).await?;

    app.put(format!("/api/admin/clients/{}", client.id))
        .token(&token)
        .json(json!({
            "name": "Renamed",
            "grant_types": ["client_credentials"],
            "scopes": ["read", "write"],
            "rate_limit_per_minute": 5,
        }))
        .await
        .assert_ok()
        .assert_json_path("name", "Renamed");

    let stored = OauthClient::find(client.id).await?.expect("client");
    assert_eq!(stored.name, "Renamed");
    assert_eq!(stored.rate_limit_per_minute, Some(5));
    assert_eq!(stored.scopes.0, vec!["read".to_owned(), "write".to_owned()]);
    assert!(
        stored.secret_matches(app::models::FACTORY_SECRET),
        "updating must not touch the secret"
    );

    app.assert_database_has(
        "audit_logs",
        json!({ "action": "oauth_client.updated", "subject_id": client.id.to_string() }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn revoking_a_client_revokes_its_tokens(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;
    let user = User::factory().create().await?;
    let client = client_with_scopes(&["read"]).await?;
    let issued = issue_tokens(&client, &Grant::new(Some(user.id), vec!["read".to_owned()])).await?;

    app.delete(format!("/api/admin/clients/{}", client.id))
        .token(&token)
        .await
        .assert_no_content();
    // Revoking twice is harmless.
    app.delete(format!("/api/admin/clients/{}", client.id))
        .token(&token)
        .await
        .assert_no_content();

    let stored = OauthClient::find(client.id)
        .await?
        .expect("the row is kept for the logs");
    assert!(stored.is_revoked());

    let access = OauthAccessToken::first_where(OauthAccessToken::token_hash.eq(tokens::digest(&issued.access_token)))
        .await?
        .expect("access token");
    assert!(access.revoked_at.is_some());

    let refresh = OauthRefreshToken::first_where(OauthRefreshToken::oauth_client_id.eq(client.id))
        .await?
        .expect("refresh token");
    assert!(refresh.revoked_at.is_some());

    app.put(format!("/api/admin/clients/{}", client.id))
        .token(&token)
        .json(client_payload())
        .await
        .assert_status(409);

    assert_eq!(
        AuditLog::query()
            .filter(AuditLog::action.eq("oauth_client.revoked"))
            .count()
            .await?,
        1,
        "only the first revocation is audited"
    );

    Ok(())
}

#[laravel::test]
async fn rotating_a_secret_invalidates_the_old_one(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;
    let client = client_with_scopes(&["read"]).await?;

    let rotated = app
        .post(format!("/api/admin/clients/{}/secret", client.id))
        .token(&token)
        .await
        .assert_ok()
        .json();

    let secret = rotated["client_secret"].as_str().expect("secret").to_owned();

    let request = |secret: &str| {
        app.post("/api/oauth/token").form(json!({
            "grant_type": "client_credentials",
            "client_id": client.client_id,
            "client_secret": secret,
        }))
    };

    request(app::models::FACTORY_SECRET).await.assert_unauthorized();
    request(&secret).await.assert_ok();

    app.assert_database_has("audit_logs", json!({ "action": "oauth_client.secret_rotated" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn public_clients_have_no_secret_to_rotate(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;
    let client = OauthClient::factory().public().create().await?;

    app.post(format!("/api/admin/clients/{}/secret", client.id))
        .token(&token)
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn tokens_can_be_listed_and_revoked(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;
    let user = User::factory().create().await?;
    let client = client_with_scopes(&["read"]).await?;
    let issued = issue_tokens(&client, &Grant::new(Some(user.id), vec!["read".to_owned()])).await?;

    let listed = app
        .get(format!("/api/admin/tokens?oauth_client_id={}", client.id))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_missing_path("data.0.token_hash")
        .json();

    let id = listed["data"][0]["id"].as_i64().expect("token id");

    app.get(format!("/api/admin/tokens?oauth_client_id={}&active=false", client.id))
        .token(&token)
        .await
        .assert_json_count_at("data", 0);

    app.delete(format!("/api/admin/tokens/{id}"))
        .token(&token)
        .await
        .assert_no_content();

    // The token stops working at the gateway and its refresh token is revoked with it.
    app.get("/api/gateway/billing/x")
        .token(&issued.access_token)
        .await
        .assert_unauthorized();

    let refresh = OauthRefreshToken::first_where(OauthRefreshToken::oauth_client_id.eq(client.id))
        .await?
        .expect("refresh token");
    assert!(refresh.revoked_at.is_some());

    app.get(format!("/api/admin/tokens?oauth_client_id={}&active=false", client.id))
        .token(&token)
        .await
        .assert_json_count_at("data", 1);

    app.assert_database_has(
        "audit_logs",
        json!({ "action": "oauth_token.revoked", "subject_id": id.to_string() }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn request_logs_can_be_filtered(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;
    let client = client_with_scopes(&["read"]).await?;

    let log = async |path: &str, status: i16, client_id: Option<i64>, created_at: &str| {
        create!(ApiRequestLog {
            oauth_client_id: client_id,
            method: "GET",
            path,
            status,
            duration_ms: 10,
            created_at: created_at.parse::<laravel::time::Timestamp>().expect("timestamp"),
        })
        .await
    };

    log(
        "/api/gateway/billing/invoices",
        200,
        Some(client.id),
        "2026-01-10T12:00:00Z",
    )
    .await?;
    log(
        "/api/gateway/billing/refunds",
        502,
        Some(client.id),
        "2026-01-11T12:00:00Z",
    )
    .await?;
    log("/api/gateway/inventory/items", 200, None, "2026-02-01T12:00:00Z").await?;

    let count = async |query: &str| -> serde_json::Value {
        app.get(format!("/api/admin/logs/requests?path_prefix=/api/gateway&{query}"))
            .token(&token)
            .await
            .assert_ok()
            .json()["data"]
            .clone()
    };

    assert_eq!(count("").await.as_array().expect("array").len(), 3);
    assert_eq!(
        count(&format!("oauth_client_id={}", client.id))
            .await
            .as_array()
            .expect("array")
            .len(),
        2
    );
    assert_eq!(count("status=502").await.as_array().expect("array").len(), 1);
    assert_eq!(
        count("path_prefix=/api/gateway/billing")
            .await
            .as_array()
            .expect("array")
            .len(),
        2
    );
    assert_eq!(
        count("from=2026-01-11&to=2026-01-31")
            .await
            .as_array()
            .expect("array")
            .len(),
        1
    );
    assert_eq!(count("to=2026-01-10").await.as_array().expect("array").len(), 1);

    app.get("/api/admin/logs/requests?from=2026-02-01&to=2026-01-01")
        .token(&token)
        .await
        .assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn the_audit_log_records_who_did_what(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let gateway_client = client_with_scopes(&["admin"]).await?;
    let token = token_for(&gateway_client, Some(&admin), &["admin"]).await?;

    app.post("/api/admin/clients")
        .token(&token)
        .json(client_payload())
        .await
        .assert_created();

    app.get("/api/admin/logs/audit?action=oauth_client.created")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.actor_id", admin.id)
        .assert_json_path("data.0.subject_type", "oauth_client");

    app.get("/api/admin/logs/audit?action=something.else")
        .token(&token)
        .await
        .assert_json_count_at("data", 0);

    Ok(())
}
