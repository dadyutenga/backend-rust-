use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_can_register(app: Application) {
    app.post("/register")
        .json(json!({
            "name": "Ada Lovelace",
            "email": "Ada@Example.com",
            "password": "correct-horse-battery-9",
            "password_confirmation": "correct-horse-battery-9",
        }))
        .await
        .assert_created()
        .assert_json_path("email", "ada@example.com")
        .assert_json_missing_path("password");

    app.assert_database_has("users", json!({ "email": "ada@example.com", "is_admin": false }))
        .await;
}

#[laravel::test]
async fn registration_rejects_duplicate_emails(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/register")
        .json(json!({
            "name": "Someone",
            "email": user.email,
            "password": "correct-horse-battery-9",
            "password_confirmation": "correct-horse-battery-9",
        }))
        .await
        .assert_invalid(&["email"]);

    Ok(())
}

#[laravel::test]
async fn users_can_log_in_and_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let response = app
        .post("/login")
        .json(json!({ "email": user.email, "password": "password" }))
        .await;

    response
        .assert_ok()
        .assert_authenticated_as(&user)
        .assert_json_missing_path("password");

    app.post("/logout")
        .with_cookies_from(&response)
        .header("accept", "application/json")
        .await
        .assert_no_content()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn bad_credentials_do_not_log_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .json(json!({ "email": user.email, "password": "wrong" }))
        .await
        .assert_unprocessable()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn repeated_failed_logins_are_throttled(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for _ in 0..5 {
        app.post("/login")
            .json(json!({ "email": user.email, "password": "wrong" }))
            .await
            .assert_unprocessable();
    }

    app.post("/login")
        .json(json!({ "email": user.email, "password": "password" }))
        .await
        .assert_too_many_requests();

    Ok(())
}
