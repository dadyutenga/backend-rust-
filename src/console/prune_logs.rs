use laravel::console::{Console, command};
use laravel::db::{self, col};
use laravel::time::{Dates, ToSpan};

use crate::config::gateway::Gateway;

/// Delete request logs older than the retention period (and audit logs with --audit).
#[command("logs:prune")]
pub async fn prune_logs(
    /// Days to keep; defaults to LOG_RETENTION_DAYS.
    #[arg(long)]
    days: Option<i64>,
    /// Prune the audit log as well.
    #[arg(long)]
    audit: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let app_config = laravel::config();
    let days = days.unwrap_or(app_config.section::<Gateway>().log_retention_days);

    if days < 1 {
        console.error("The retention period must be at least one day.");

        return Ok(1);
    }

    let cutoff = laravel::now().minus(days.days());

    let requests = db::table("api_request_logs")
        .filter(col("created_at").lt(&cutoff))
        .delete()
        .await?;
    console.info(format!(
        "Deleted {requests} request log entries older than {days} days."
    ));

    if audit {
        let entries = db::table("audit_logs")
            .filter(col("created_at").lt(&cutoff))
            .delete()
            .await?;
        console.info(format!("Deleted {entries} audit log entries older than {days} days."));
    }

    Ok(0)
}
