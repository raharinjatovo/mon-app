mod inspire;

use laravel::schedule::{self, Schedule};

use crate::models::User;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.call(report_users).daily();
}

pub async fn report_users() -> laravel::Result<()> {
    let count = User::query().count().await?;

    tracing::info!(count, "registered users");

    Ok(())
}
