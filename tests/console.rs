use app::models::{ApiRequestLog, AuditLog, OauthClient, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};

#[laravel::test]
async fn it_creates_a_confidential_client(app: Application) -> laravel::Result<()> {
    app.command("oauth:client Reporting --scope reports:read --scope reports:write --rate-limit 30")
        .await
        .assert_successful()
        .assert_output_contains("client_id:")
        .assert_output_contains("client_secret:");

    let client = OauthClient::first_where(OauthClient::name.eq("Reporting"))
        .await?
        .expect("client");

    assert!(client.is_confidential());
    assert_eq!(
        client.scopes.0,
        vec!["reports:read".to_owned(), "reports:write".to_owned()]
    );
    assert_eq!(client.rate_limit_per_minute, Some(30));
    assert_eq!(client.grant_types.0, vec![app::models::GrantType::ClientCredentials]);

    Ok(())
}

#[laravel::test]
async fn it_creates_a_public_authorization_code_client(app: Application) -> laravel::Result<()> {
    app.command("oauth:client Mobile --public --grant authorization_code --grant refresh_token --redirect-uri https://app.example.com/cb")
        .await
        .assert_successful()
        .assert_output_contains("public client");

    let client = OauthClient::first_where(OauthClient::name.eq("Mobile"))
        .await?
        .expect("client");

    assert!(!client.is_confidential());
    assert!(client.allows_redirect("https://app.example.com/cb"));

    Ok(())
}

#[laravel::test]
async fn it_rejects_bad_client_definitions(app: Application) {
    app.command("oauth:client Broken --grant password")
        .await
        .assert_failed();
    app.command("oauth:client Broken --grant authorization_code")
        .await
        .assert_failed();

    app.assert_database_missing("oauth_clients", json!({ "name": "Broken" }))
        .await;
}

#[laravel::test]
async fn it_grants_and_revokes_administrator_access(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.command(&format!("users:admin {}", user.email.to_uppercase()))
        .await
        .assert_successful();
    assert!(User::find(user.id).await?.expect("user").is_admin);

    app.command(&format!("users:admin {} --revoke", user.email))
        .await
        .assert_successful();
    assert!(!User::find(user.id).await?.expect("user").is_admin);

    app.command("users:admin nobody@example.com").await.assert_failed();

    Ok(())
}

async fn log_aged(days: i64) -> laravel::Result<()> {
    create!(ApiRequestLog {
        method: "GET",
        path: "/api/gateway/x",
        status: 200,
        duration_ms: 1,
        created_at: laravel::now().minus(days.days()).timestamp(),
    })
    .await?;

    Ok(())
}

async fn audit_aged(days: i64) -> laravel::Result<()> {
    create!(AuditLog {
        action: "oauth_client.created",
        subject_type: "oauth_client",
        subject_id: "1",
        metadata: laravel::db::Json(json!({})),
        created_at: laravel::now().minus(days.days()).timestamp(),
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn it_prunes_old_request_logs(app: Application) -> laravel::Result<()> {
    log_aged(100).await?;
    log_aged(91).await?;
    log_aged(89).await?;
    audit_aged(100).await?;

    app.command("logs:prune").await.assert_successful();

    assert_eq!(
        ApiRequestLog::query().count().await?,
        1,
        "only the log inside the retention period remains"
    );
    assert_eq!(
        AuditLog::query().count().await?,
        1,
        "the audit log is kept unless asked for"
    );

    Ok(())
}

#[laravel::test]
async fn it_prunes_the_audit_log_on_request(app: Application) -> laravel::Result<()> {
    audit_aged(100).await?;
    audit_aged(10).await?;
    log_aged(10).await?;

    app.command("logs:prune --audit --days 30").await.assert_successful();

    assert_eq!(AuditLog::query().count().await?, 1);
    assert_eq!(ApiRequestLog::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn it_refuses_a_zero_day_retention(app: Application) -> laravel::Result<()> {
    log_aged(1).await?;

    app.command("logs:prune --days 0").await.assert_failed();

    assert_eq!(ApiRequestLog::query().count().await?, 1);

    Ok(())
}
