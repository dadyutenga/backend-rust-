use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::Serialize;

use super::analytics_overviews::Period;
use crate::support::analytics::{self, window};

#[derive(db::FromRow)]
struct DailyTotals {
    day: Date,
    requests: i64,
    avg_duration_ms: Option<f64>,
}

#[derive(db::FromRow)]
struct DailyFailures {
    day: Date,
    failed: i64,
}

#[derive(Serialize)]
pub struct Day {
    day: Date,
    requests: i64,
    failed_requests: i64,
    avg_duration_ms: Option<f64>,
}

/// One entry per UTC day in the range, including days without traffic.
pub async fn index(Query(period): Query<Period>) -> laravel::Result<Json<Vec<Day>>> {
    let window = window(period.from, period.to)?;

    let totals: HashMap<Date, DailyTotals> = window
        .requests()
        .select((
            col("created_at").date().alias("day"),
            col("*").count().alias("requests"),
            col("duration_ms").avg().alias("avg_duration_ms"),
        ))
        .group_by([col("created_at").date()])
        .get::<DailyTotals>()
        .await?
        .into_iter()
        .map(|totals| (totals.day, totals))
        .collect();

    let failures: HashMap<Date, i64> = window
        .requests()
        .filter(analytics::failed())
        .select((col("created_at").date().alias("day"), col("*").count().alias("failed")))
        .group_by([col("created_at").date()])
        .get::<DailyFailures>()
        .await?
        .into_iter()
        .map(|failures| (failures.day, failures.failed))
        .collect();

    let mut days = Vec::new();
    let mut day = window.first_day;

    while day <= window.last_day {
        let totals = totals.get(&day);

        days.push(Day {
            day,
            requests: totals.map_or(0, |totals| totals.requests),
            failed_requests: failures.get(&day).copied().unwrap_or(0),
            avg_duration_ms: totals.and_then(|totals| totals.avg_duration_ms),
        });

        day = day.tomorrow()?;
    }

    Ok(Json(days))
}
