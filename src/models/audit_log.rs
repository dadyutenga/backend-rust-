use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

#[model]
pub struct AuditLog {
    pub id: i64,
    pub actor_id: Option<i64>,
    pub action: String,
    pub subject_type: String,
    pub subject_id: String,
    pub metadata: Json<Value>,
    pub ip_address: Option<String>,
    pub created_at: Timestamp,
}
