use app::actions::oauth::{Grant, issue_tokens};
use app::models::{ApiRequestLog, OauthAccessToken, OauthClient, User};
use app::support::tokens;
use laravel::db::Json;
use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

fn gateway_app() -> Application {
    app::testing::configure()
        .with_env(
            "GATEWAY_UPSTREAMS",
            "billing=https://billing.internal,inventory=https://inventory.internal/api/",
        )
        .create()
}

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

#[laravel::test(app = gateway_app)]
async fn requests_without_a_token_are_rejected_and_logged(app: Application) -> laravel::Result<()> {
    app.get("/api/gateway/billing/invoices")
        .await
        .assert_unauthorized()
        .assert_header("www-authenticate", "Bearer")
        .assert_json_path("error", "invalid_request");

    app.assert_database_has(
        "api_request_logs",
        json!({ "path": "/api/gateway/billing/invoices", "status": 401, "oauth_client_id": null, "error": "invalid_request" }),
    )
    .await;

    Ok(())
}

#[laravel::test(app = gateway_app)]
async fn unknown_tokens_are_rejected(app: Application) {
    app.get("/api/gateway/billing/invoices")
        .token("not-a-real-token")
        .await
        .assert_unauthorized()
        .assert_header_contains("www-authenticate", "invalid_token");
}

#[laravel::test(app = gateway_app)]
async fn expired_and_revoked_tokens_are_rejected(app: Application) -> laravel::Result<()> {
    let client = client_with_scopes(&["billing"]).await?;

    let expired = token_for(&client, None, &["billing"]).await?;
    update!(OauthAccessToken::query().filter(OauthAccessToken::token_hash.eq(tokens::digest(&expired))) {
        expires_at: laravel::now().minus(1.minute()).timestamp(),
    })
    .await?;

    let revoked = token_for(&client, None, &["billing"]).await?;
    update!(OauthAccessToken::query().filter(OauthAccessToken::token_hash.eq(tokens::digest(&revoked))) {
        revoked_at: laravel::now(),
    })
    .await?;

    app.get("/api/gateway/billing/x")
        .token(&expired)
        .await
        .assert_unauthorized();
    app.get("/api/gateway/billing/x")
        .token(&revoked)
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test(app = gateway_app)]
async fn tokens_of_revoked_clients_are_rejected(app: Application) -> laravel::Result<()> {
    let mut client = client_with_scopes(&["billing"]).await?;
    let token = token_for(&client, None, &["billing"]).await?;

    update!(client {
        revoked_at: laravel::now()
    })
    .await?;

    app.get("/api/gateway/billing/x")
        .token(&token)
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test(app = gateway_app)]
async fn authorized_requests_are_proxied_to_the_upstream(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "billing.internal/*",
        client::response()
            .status(201)
            .header("content-type", "application/json")
            .body(r#"{"ok":true}"#),
    );

    let client = client_with_scopes(&["billing:read"]).await?;
    let user = User::factory().create().await?;
    let token = token_for(&client, Some(&user), &["billing:read"]).await?;

    app.get("/api/gateway/billing/invoices/42?page=2&sort=asc")
        .token(&token)
        .header("accept", "application/json")
        .header("x-gateway-client-id", "spoofed")
        .header("cookie", "session=secret")
        .await
        .assert_status(201)
        .assert_header("content-type", "application/json")
        .assert_header_present("x-ratelimit-limit")
        .assert_json_path("ok", true);

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        request.url() == "https://billing.internal/invoices/42?page=2&sort=asc"
            && request.has_header("x-gateway-client-id", &client.client_id)
            && request.has_header("x-gateway-user-id", &user.id.to_string())
            && request.has_header("x-gateway-scopes", "billing:read")
            && request.has_header("accept", "application/json")
            && request.header("authorization").is_none()
            && request.header("cookie").is_none()
    });

    Ok(())
}

#[laravel::test(app = gateway_app)]
async fn upstream_base_paths_are_preserved(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    let client = client_with_scopes(&["inventory"]).await?;
    let token = token_for(&client, None, &["inventory"]).await?;

    app.get("/api/gateway/inventory/items").token(&token).await.assert_ok();

    http.assert_sent(|request| request.url() == "https://inventory.internal/api/items");

    Ok(())
}

#[laravel::test(app = gateway_app)]
async fn request_bodies_are_forwarded(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    let client = client_with_scopes(&["billing"]).await?;
    let token = token_for(&client, None, &["billing"]).await?;

    app.post("/api/gateway/billing/invoices")
        .token(&token)
        .json(json!({ "amount": 500 }))
        .await
        .assert_ok();

    http.assert_sent(|request| request.method() == laravel::http::Method::POST && request.data()["amount"] == 500);

    Ok(())
}

#[laravel::test(app = gateway_app)]
async fn write_requests_need_a_write_scope(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    let client = client_with_scopes(&["billing:read", "billing:write"]).await?;
    let read_only = token_for(&client, None, &["billing:read"]).await?;

    app.post("/api/gateway/billing/invoices")
        .token(&read_only)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("error", "insufficient_scope")
        .assert_header_contains("www-authenticate", "billing:write");

    app.get("/api/gateway/billing/invoices")
        .token(&read_only)
        .await
        .assert_ok();

    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = gateway_app)]
async fn scopes_for_other_services_do_not_grant_access(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    let client = client_with_scopes(&["inventory"]).await?;
    let token = token_for(&client, None, &["inventory"]).await?;

    app.get("/api/gateway/billing/invoices")
        .token(&token)
        .await
        .assert_forbidden();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = gateway_app)]
async fn unknown_services_are_not_found(app: Application) -> laravel::Result<()> {
    let client = client_with_scopes(&["nowhere"]).await?;
    let token = token_for(&client, None, &["nowhere"]).await?;

    app.get("/api/gateway/nowhere/x")
        .token(&token)
        .await
        .assert_not_found()
        .assert_json_path("error", "unknown_service");

    Ok(())
}

#[laravel::test(app = gateway_app)]
async fn path_traversal_is_refused(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    let client = client_with_scopes(&["billing"]).await?;
    let token = token_for(&client, None, &["billing"]).await?;

    for path in [
        "/api/gateway/billing/%2e%2e/admin",
        "/api/gateway/billing/a/%2E%2E/%2E%2E/b",
        "/api/gateway/billing/a%5Cb",
    ] {
        app.get(path).token(&token).await.assert_bad_request();
    }

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = gateway_app)]
async fn clients_are_rate_limited_individually(app: Application) -> laravel::Result<()> {
    let _http = client::fake();

    let limited = create!(OauthClient::factory() { rate_limit_per_minute: 2 }).await?;
    let other = OauthClient::factory().create().await?;

    let limited_token = token_for(&limited, None, &["read"]).await?;
    let other_token = token_for(&other, None, &["read"]).await?;

    for _ in 0..2 {
        app.get("/api/gateway/billing/x")
            .token(&limited_token)
            .await
            .assert_status(403);
    }

    app.get("/api/gateway/billing/x")
        .token(&limited_token)
        .await
        .assert_too_many_requests()
        .assert_header_present("retry-after")
        .assert_json_path("error", "rate_limited");

    app.get("/api/gateway/billing/x")
        .token(&other_token)
        .await
        .assert_status(403);

    app.assert_database_has(
        "api_request_logs",
        json!({ "oauth_client_id": limited.id, "status": 429, "error": "rate_limited" }),
    )
    .await;

    Ok(())
}

#[laravel::test(app = gateway_app)]
async fn upstream_failures_become_gateway_errors(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("billing.internal/*", client::failed_connection());

    let client = client_with_scopes(&["billing"]).await?;
    let token = token_for(&client, None, &["billing"]).await?;

    app.get("/api/gateway/billing/x")
        .token(&token)
        .await
        .assert_status(502)
        .assert_json_path("error", "bad_gateway");

    Ok(())
}

#[laravel::test(app = gateway_app)]
async fn proxied_requests_are_logged_with_their_identity(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("billing.internal/*", 204);

    let client = client_with_scopes(&["billing"]).await?;
    let user = User::factory().create().await?;
    let token = token_for(&client, Some(&user), &["billing"]).await?;

    app.get("/api/gateway/billing/invoices?secret=1")
        .token(&token)
        .header("user-agent", "gateway-test/1.0")
        .await
        .assert_status(204);

    let log = ApiRequestLog::query().latest(ApiRequestLog::id).first_or_fail().await?;

    assert_eq!(log.oauth_client_id, Some(client.id));
    assert_eq!(log.user_id, Some(user.id));
    assert_eq!(log.method, "GET");
    assert_eq!(log.path, "/api/gateway/billing/invoices");
    assert_eq!(log.status, 204);
    assert_eq!(log.user_agent.as_deref(), Some("gateway-test/1.0"));
    assert!(log.error.is_none());
    assert!(log.duration_ms >= 0);

    Ok(())
}

#[laravel::test(app = gateway_app)]
async fn token_usage_is_recorded(app: Application) -> laravel::Result<()> {
    let _http = client::fake();

    let client = client_with_scopes(&["billing"]).await?;
    let token = token_for(&client, None, &["billing"]).await?;

    app.get("/api/gateway/billing/x").token(&token).await.assert_ok();

    let stored = OauthAccessToken::first_where(OauthAccessToken::token_hash.eq(tokens::digest(&token)))
        .await?
        .unwrap();

    assert!(stored.last_used_at.is_some());

    Ok(())
}
