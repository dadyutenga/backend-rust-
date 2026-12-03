use app::actions::oauth::{Grant, issue_tokens};
use app::models::{ApiRequestLog, OauthClient, User};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin_token() -> laravel::Result<String> {
    let admin = User::factory().admin().create().await?;
    let client = create!(OauthClient::factory() { scopes: Json(vec!["admin".to_owned()]) }).await?;

    Ok(
        issue_tokens(&client, &Grant::new(Some(admin.id), vec!["admin".to_owned()]))
            .await?
            .access_token,
    )
}

async fn log(
    path: &str,
    status: i16,
    duration_ms: i32,
    client: Option<&OauthClient>,
    day: &str,
) -> laravel::Result<()> {
    create!(ApiRequestLog {
        oauth_client_id: client.map(|client| client.id),
        method: "GET",
        path,
        status,
        duration_ms,
        created_at: format!("{day}T12:00:00Z").parse::<laravel::time::Timestamp>()?,
    })
    .await?;

    Ok(())
}

/// Two clients and five requests over three days; the middle day has no traffic and the last has an unauthenticated request.
async fn seed() -> laravel::Result<()> {
    let alpha = create!(OauthClient::factory() { name: "Alpha" }).await?;
    let beta = create!(OauthClient::factory() { name: "Beta" }).await?;

    log("/api/gateway/a", 200, 10, Some(&alpha), "2026-01-01").await?;
    log("/api/gateway/a", 500, 30, Some(&alpha), "2026-01-01").await?;
    log("/api/gateway/b", 200, 20, Some(&beta), "2026-01-01").await?;
    log("/api/gateway/c", 401, 50, None, "2026-01-03").await?;
    log("/api/gateway/a", 429, 40, Some(&beta), "2026-01-03").await?;

    Ok(())
}

const RANGE: &str = "from=2026-01-01&to=2026-01-03";

#[laravel::test]
async fn the_overview_summarises_traffic(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;
    seed().await?;

    app.get(format!("/api/admin/analytics/overview?{RANGE}"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("from", "2026-01-01")
        .assert_json_path("to", "2026-01-03")
        .assert_json_path("total_requests", 5)
        .assert_json_path("failed_requests", 3)
        .assert_json_path("server_errors", 1)
        .assert_json_path("rate_limited", 1)
        .assert_json_path("error_rate", 0.6)
        .assert_json_path("avg_duration_ms", 30.0)
        .assert_json_path("unique_clients", 2);

    Ok(())
}

#[laravel::test]
async fn the_overview_of_an_empty_range_is_zero(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;

    app.get("/api/admin/analytics/overview?from=2025-01-01&to=2025-01-02")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("total_requests", 0)
        .assert_json_path("error_rate", 0.0)
        .assert_json_path("avg_duration_ms", serde_json::Value::Null)
        .assert_json_path("unique_clients", 0);

    Ok(())
}

#[laravel::test]
async fn the_timeline_has_an_entry_for_every_day(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;
    seed().await?;

    app.get(format!("/api/admin/analytics/timeline?{RANGE}"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json(json!([
            { "day": "2026-01-01", "requests": 3, "failed_requests": 1, "avg_duration_ms": 20.0 },
            { "day": "2026-01-02", "requests": 0, "failed_requests": 0, "avg_duration_ms": null },
            { "day": "2026-01-03", "requests": 2, "failed_requests": 2, "avg_duration_ms": 45.0 },
        ]));

    Ok(())
}

#[laravel::test]
async fn the_timeline_defaults_to_the_last_thirty_days(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;

    app.get("/api/admin/analytics/timeline")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count(30)
        .assert_json_path("29.day", laravel::time::today().to_string());

    Ok(())
}

#[laravel::test]
async fn endpoints_are_ranked_by_traffic(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;
    seed().await?;

    app.get(format!("/api/admin/analytics/endpoints?{RANGE}"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json(json!([
            { "path": "/api/gateway/a", "requests": 3, "failed_requests": 2 },
            { "path": "/api/gateway/b", "requests": 1, "failed_requests": 0 },
            { "path": "/api/gateway/c", "requests": 1, "failed_requests": 1 },
        ]));

    Ok(())
}

#[laravel::test]
async fn client_usage_ignores_unauthenticated_requests(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;
    seed().await?;

    app.get(format!("/api/admin/analytics/clients?{RANGE}"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count(2)
        .assert_json(json!([
            { "name": "Alpha", "requests": 2, "failed_requests": 1, "avg_duration_ms": 20.0 },
            { "name": "Beta", "requests": 2, "failed_requests": 1, "avg_duration_ms": 30.0 },
        ]));

    Ok(())
}

#[laravel::test]
async fn ranges_are_validated(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;

    for path in ["overview", "timeline", "endpoints", "clients"] {
        app.get(format!("/api/admin/analytics/{path}?from=2026-02-01&to=2026-01-01"))
            .token(&token)
            .await
            .assert_unprocessable();

        app.get(format!("/api/admin/analytics/{path}?from=2024-01-01&to=2026-01-01"))
            .token(&token)
            .await
            .assert_unprocessable();
    }

    Ok(())
}

#[laravel::test]
async fn analytics_are_admin_only(app: Application) -> laravel::Result<()> {
    app.get("/api/admin/analytics/overview").await.assert_unauthorized();

    let member = User::factory().create().await?;
    let client = create!(OauthClient::factory() { scopes: Json(vec!["admin".to_owned()]) }).await?;
    let token = issue_tokens(&client, &Grant::new(Some(member.id), vec!["admin".to_owned()]))
        .await?
        .access_token;

    app.get("/api/admin/analytics/overview")
        .token(&token)
        .await
        .assert_forbidden();

    Ok(())
}
