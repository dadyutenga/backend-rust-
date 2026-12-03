mod admin_user;
mod inspire;
mod oauth_client;
mod prune_logs;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.command("logs:prune").daily();
}
