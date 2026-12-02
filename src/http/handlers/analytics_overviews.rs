use laravel::db::col;
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::support::analytics::{self, window};

#[laravel::query]
pub struct Period {
    pub from: Option<Date>,
    pub to: Option<Date>,
}

#[derive(Serialize)]
pub struct Overview {
    from: Date,
    to: Date,
    total_requests: u64,
    failed_requests: u64,
    server_errors: u64,
    rate_limited: u64,
    error_rate: f64,
    avg_duration_ms: Option<f64>,
    unique_clients: i64,
}

pub async fn show(Query(period): Query<Period>) -> laravel::Result<Json<Overview>> {
    let window = window(period.from, period.to)?;

    let total_requests = window.requests().count().await?;
    let failed_requests = window.requests().filter(analytics::failed()).count().await?;
    let server_errors = window.requests().filter(col("status").ge(500)).count().await?;
    let rate_limited = window.requests().filter(col("status").eq(429)).count().await?;
    let avg_duration_ms = window.requests().avg("duration_ms").await?;

    let unique_clients = window
        .requests()
        .select([col("oauth_client_id").count_distinct()])
        .first::<i64>()
        .await?
        .unwrap_or_default();

    let error_rate = if total_requests == 0 {
        0.0
    } else {
        failed_requests as f64 / total_requests as f64
    };

    Ok(Json(Overview {
        from: window.first_day,
        to: window.last_day,
        total_requests,
        failed_requests,
        server_errors,
        rate_limited,
        error_rate,
        avg_duration_ms,
        unique_clients,
    }))
}
