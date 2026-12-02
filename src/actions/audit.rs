use laravel::db::Json;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::Value;

use crate::http::middleware::Principal;
use crate::models::AuditLog;

pub async fn record(
    principal: &Principal,
    request: &Request,
    action: &str,
    subject_type: &str,
    subject_id: impl ToString,
    metadata: Value,
) -> laravel::Result<()> {
    create!(AuditLog {
        actor_id: principal.user.as_ref().map(|user| user.id),
        action,
        subject_type,
        subject_id: subject_id.to_string(),
        metadata: Json(metadata),
        ip_address: request.ip().to_string(),
        created_at: laravel::now(),
    })
    .await?;

    Ok(())
}
