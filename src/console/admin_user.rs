use laravel::console::{Console, command};
use laravel::model::update;

use crate::models::User;

/// Grant or revoke administrator access for a user.
#[command("users:admin")]
pub async fn set_admin(
    /// The user's email address.
    email: String,
    /// Remove administrator access instead of granting it.
    #[arg(long)]
    revoke: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(mut user) = User::first_where(User::email.eq(email.to_lowercase())).await? else {
        console.error(format!("No user with the email `{email}`."));

        return Ok(1);
    };

    update!(user { is_admin: !revoke }).await?;

    console.success(format!(
        "{} is {} an administrator.",
        user.email,
        if revoke { "no longer" } else { "now" }
    ));

    Ok(0)
}
