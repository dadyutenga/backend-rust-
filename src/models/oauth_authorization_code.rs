use laravel::db::Json;
use laravel::model::model;
use laravel::time::{Dates, Timestamp};

#[model]
pub struct OauthAuthorizationCode {
    pub id: i64,
    pub code_hash: String,
    pub grant_id: String,
    pub oauth_client_id: i64,
    pub user_id: i64,
    pub scopes: Json<Vec<String>>,
    pub redirect_uri: String,
    pub code_challenge: String,
    pub code_challenge_method: String,
    pub expires_at: Timestamp,
    pub used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl OauthAuthorizationCode {
    pub fn is_expired(&self) -> bool {
        self.expires_at.is_past()
    }
}
