use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::models::ApiRequestLog;
use crate::support::analytics;

#[laravel::query]
pub struct LogFilters {
    oauth_client_id: Option<i64>,
    user_id: Option<i64>,
    status: Option<i16>,
    method: Option<String>,
    path_prefix: Option<String>,
    from: Option<Date>,
    to: Option<Date>,
}

pub async fn index(Query(filters): Query<LogFilters>) -> laravel::Result<Json<Paginator<ApiRequestLog>>> {
    let (from, to) = analytics::bounds(filters.from, filters.to)?;

    let logs = ApiRequestLog::query()
        .when_some(filters.oauth_client_id, |query, id| {
            query.filter(ApiRequestLog::oauth_client_id.eq(id))
        })
        .when_some(filters.user_id, |query, id| query.filter(ApiRequestLog::user_id.eq(id)))
        .when_some(filters.status, |query, status| {
            query.filter(ApiRequestLog::status.eq(status))
        })
        .when_some(filters.method, |query, method| {
            query.filter(ApiRequestLog::method.eq(method.to_uppercase()))
        })
        .when_some(filters.path_prefix, |query, prefix| {
            query.filter(ApiRequestLog::path.starts_with(prefix))
        })
        .when_some(from, |query, from| query.filter(ApiRequestLog::created_at.ge(from)))
        .when_some(to, |query, to| query.filter(ApiRequestLog::created_at.lt(to)))
        .order_by(ApiRequestLog::id.desc())
        .paginate(50)
        .await?;

    Ok(Json(logs))
}
