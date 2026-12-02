use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::prelude::*;
use serde::Serialize;

use super::analytics_overviews::Period;
use crate::support::analytics::{self, window};

const TOP: u64 = 20;

#[derive(db::FromRow)]
struct Totals {
    path: String,
    requests: i64,
    avg_duration_ms: Option<f64>,
}

#[derive(Serialize)]
pub struct Endpoint {
    path: String,
    requests: i64,
    failed_requests: i64,
    avg_duration_ms: Option<f64>,
}

#[derive(db::FromRow)]
struct Failures {
    path: String,
    failed: i64,
}

/// The twenty most requested paths in the range.
pub async fn index(Query(period): Query<Period>) -> laravel::Result<Json<Vec<Endpoint>>> {
    let window = window(period.from, period.to)?;

    let totals = window
        .requests()
        .select((
            "path",
            col("*").count().alias("requests"),
            col("duration_ms").avg().alias("avg_duration_ms"),
        ))
        .group_by(["path"])
        .order_by(col("*").count().desc())
        .order_by("path")
        .limit(TOP)
        .get::<Totals>()
        .await?;

    let paths: Vec<&str> = totals.iter().map(|totals| totals.path.as_str()).collect();

    let failures: HashMap<String, i64> = window
        .requests()
        .filter(analytics::failed() & col("path").is_in(&paths))
        .select(("path", col("*").count().alias("failed")))
        .group_by(["path"])
        .get::<Failures>()
        .await?
        .into_iter()
        .map(|failures| (failures.path, failures.failed))
        .collect();

    let endpoints = totals
        .into_iter()
        .map(|totals| Endpoint {
            failed_requests: failures.get(&totals.path).copied().unwrap_or(0),
            path: totals.path,
            requests: totals.requests,
            avg_duration_ms: totals.avg_duration_ms,
        })
        .collect();

    Ok(Json(endpoints))
}
