use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

pub async fn store(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Json<User>> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", login.email, login.request().ip());

    rate_limit::check(&key, limit).await??;

    let user = match auth
        .attempt(&login.email, &login.password)
        .remember(login.remember)
        .await
    {
        Ok(user) => user,
        Err(error) => {
            rate_limit::hit(&key, limit).await?;

            return Err(error);
        }
    };

    rate_limit::clear(&key).await?;

    Ok(Json(user))
}

pub async fn destroy(auth: Auth<User>) -> laravel::Result<NoContent> {
    auth.logout().await?;

    Ok(NoContent)
}
