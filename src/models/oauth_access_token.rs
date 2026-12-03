use laravel::db::Json;
use laravel::model::model;
use laravel::time::{Dates, Timestamp};

#[model]
pub struct OauthAccessToken {
    pub id: i64,
    #[serde(skip)]
    pub token_hash: String,
    pub grant_id: String,
    pub oauth_client_id: i64,
    pub user_id: Option<i64>,
    pub scopes: Json<Vec<String>>,
    pub expires_at: Timestamp,
    pub revoked_at: Option<Timestamp>,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl OauthAccessToken {
    pub fn is_active(&self) -> bool {
        self.revoked_at.is_none() && !self.expires_at.is_past()
    }

    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes.iter().any(|granted| granted == scope)
    }
}
