use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::models::AuditLog;
use crate::support::analytics;

#[laravel::query]
pub struct AuditFilters {
    actor_id: Option<i64>,
    action: Option<String>,
    subject_type: Option<String>,
    subject_id: Option<String>,
    from: Option<Date>,
    to: Option<Date>,
}

pub async fn index(Query(filters): Query<AuditFilters>) -> laravel::Result<Json<Paginator<AuditLog>>> {
    let (from, to) = analytics::bounds(filters.from, filters.to)?;

    let logs = AuditLog::query()
        .when_some(filters.actor_id, |query, id| query.filter(AuditLog::actor_id.eq(id)))
        .when_some(filters.action, |query, action| {
            query.filter(AuditLog::action.eq(action))
        })
        .when_some(filters.subject_type, |query, kind| {
            query.filter(AuditLog::subject_type.eq(kind))
        })
        .when_some(filters.subject_id, |query, id| {
            query.filter(AuditLog::subject_id.eq(id))
        })
        .when_some(from, |query, from| query.filter(AuditLog::created_at.ge(from)))
        .when_some(to, |query, to| query.filter(AuditLog::created_at.lt(to)))
        .order_by(AuditLog::id.desc())
        .paginate(50)
        .await?;

    Ok(Json(logs))
}
