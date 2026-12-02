use laravel::db::{self, Condition, col};
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::invalid;

const DEFAULT_DAYS: i64 = 30;
const MAX_DAYS: i64 = 366;

/// A half-open `[from, to)` range of instants covering whole UTC days.
pub struct Window {
    pub first_day: Date,
    pub last_day: Date,
    pub from: Timestamp,
    pub to: Timestamp,
}

impl Window {
    /// Request logs inside the window.
    pub fn requests(&self) -> db::Builder {
        db::table("api_request_logs")
            .filter(col("api_request_logs.created_at").ge(self.from) & col("api_request_logs.created_at").lt(self.to))
    }
}

/// Status codes that count as failed requests.
pub fn failed() -> Condition {
    col("api_request_logs.status").ge(400)
}

pub fn day_start(date: Date) -> laravel::Result<Timestamp> {
    Ok(date.at(0, 0, 0, 0).in_tz("UTC")?.timestamp())
}

/// Resolves optional inclusive `from`/`to` dates into instants, without defaults.
pub fn bounds(from: Option<Date>, to: Option<Date>) -> laravel::Result<(Option<Timestamp>, Option<Timestamp>)> {
    if from.zip(to).is_some_and(|(from, to)| from > to) {
        invalid!(from => "The from date must not be after the to date.");
    }

    let start = from.map(day_start).transpose()?;
    let end = to.map(|date| day_start(date.tomorrow()?)).transpose()?;

    Ok((start, end))
}

/// Resolves inclusive `from`/`to` dates, defaulting to the last 30 days and capping the span.
pub fn window(from: Option<Date>, to: Option<Date>) -> laravel::Result<Window> {
    let to = to.unwrap_or_else(laravel::time::today);
    let from = from.unwrap_or_else(|| to.saturating_sub((DEFAULT_DAYS - 1).days()));

    if from > to {
        invalid!(from => "The from date must not be after the to date.");
    }

    if from.until(to)?.get_days() >= MAX_DAYS as i32 {
        invalid!(from => "The range may span at most 366 days.");
    }

    Ok(Window {
        first_day: from,
        last_day: to,
        from: day_start(from)?,
        to: day_start(to.tomorrow()?)?,
    })
}
