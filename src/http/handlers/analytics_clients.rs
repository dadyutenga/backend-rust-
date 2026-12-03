use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::prelude::*;
use serde::Serialize;

use super::analytics_overviews::Period;
use crate::support::analytics::{self, window};

const TOP: u64 = 20;

#[derive(db::FromRow)]
struct Totals {
    oauth_client_id: i64,
    client_id: String,
    name: String,
    requests: i64,
    avg_duration_ms: Option<f64>,
}

#[derive(Serialize)]
pub struct ClientUsage {
    oauth_client_id: i64,
    client_id: String,
    name: String,
    requests: i64,
    failed_requests: i64,
    avg_duration_ms: Option<f64>,
}

#[derive(db::FromRow)]
struct Failures {
    oauth_client_id: i64,
    failed: i64,
}

/// The twenty busiest clients in the range. Requests that never authenticated are not attributed.
pub async fn index(Query(period): Query<Period>) -> laravel::Result<Json<Vec<ClientUsage>>> {
    let window = window(period.from, period.to)?;

    let totals = window
        .requests()
        .join(
            "oauth_clients",
            col("oauth_clients.id").eq(col("api_request_logs.oauth_client_id")),
        )
        .select((
            col("api_request_logs.oauth_client_id").alias("oauth_client_id"),
            col("oauth_clients.client_id").alias("client_id"),
            col("oauth_clients.name").alias("name"),
            col("*").count().alias("requests"),
            col("api_request_logs.duration_ms").avg().alias("avg_duration_ms"),
        ))
        .group_by([
            "api_request_logs.oauth_client_id",
            "oauth_clients.client_id",
            "oauth_clients.name",
        ])
        .order_by(col("*").count().desc())
        .order_by("api_request_logs.oauth_client_id")
        .limit(TOP)
        .get::<Totals>()
        .await?;

    let ids: Vec<i64> = totals.iter().map(|totals| totals.oauth_client_id).collect();

    let failures: HashMap<i64, i64> = window
        .requests()
        .filter(analytics::failed() & col("oauth_client_id").is_in(&ids))
        .select(("oauth_client_id", col("*").count().alias("failed")))
        .group_by(["oauth_client_id"])
        .get::<Failures>()
        .await?
        .into_iter()
        .map(|failures| (failures.oauth_client_id, failures.failed))
        .collect();

    let clients = totals
        .into_iter()
        .map(|totals| ClientUsage {
            failed_requests: failures.get(&totals.oauth_client_id).copied().unwrap_or(0),
            oauth_client_id: totals.oauth_client_id,
            client_id: totals.client_id,
            name: totals.name,
            requests: totals.requests,
            avg_duration_ms: totals.avg_duration_ms,
        })
        .collect();

    Ok(Json(clients))
}
