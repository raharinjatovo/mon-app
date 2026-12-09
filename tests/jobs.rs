use app::console::report_users;
use app::jobs::SendWelcomeMessage;
use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_welcome_message_job_runs_for_an_existing_user(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    SendWelcomeMessage { user_id: user.id }.handle().await
}

#[laravel::test]
async fn the_daily_user_report_runs(_app: Application) -> laravel::Result<()> {
    User::factory().create().await?;

    report_users().await
}
