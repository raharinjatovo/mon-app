use laravel::queue::{Queueable, job};

use crate::models::User;

#[derive(Queueable)]
pub struct SendWelcomeMessage {
    pub user_id: u64,
}

#[job]
impl SendWelcomeMessage {
    pub async fn handle(self) -> laravel::Result<()> {
        let user = User::find_or_fail(self.user_id).await?;

        tracing::info!(email = %user.email, "welcome message sent");

        Ok(())
    }
}
