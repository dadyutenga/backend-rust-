use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct ApiRequestLog {
    pub id: i64,
    pub request_id: Option<String>,
    pub oauth_client_id: Option<i64>,
    pub user_id: Option<i64>,
    pub method: String,
    pub path: String,
    pub status: i16,
    pub duration_ms: i32,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub error: Option<String>,
    pub created_at: Timestamp,
}
