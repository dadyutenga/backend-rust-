use laravel::db::Json;
use laravel::model::model;
use laravel::time::{Dates, Timestamp};

#[model]
pub struct OauthRefreshToken {
    pub id: i64,
    pub token_hash: String,
    pub grant_id: String,
    pub oauth_client_id: i64,
    pub user_id: Option<i64>,
    pub scopes: Json<Vec<String>>,
    pub expires_at: Timestamp,
    pub revoked_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl OauthRefreshToken {
    pub fn is_expired(&self) -> bool {
        self.expires_at.is_past()
    }
}
