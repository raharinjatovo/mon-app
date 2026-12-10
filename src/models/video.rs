use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum VideoStatus {
    Processing,
    Ready,
    Failed,
}

#[model(route_key = "public_id")]
pub struct Video {
    pub id: i64,
    pub public_id: Uuid,
    pub user_id: u64,
    pub caption: Option<String>,
    #[default]
    pub status: VideoStatus,
    pub failure_reason: Option<String>,
    pub duration_ms: Option<i32>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub size_bytes: i64,
    #[default]
    pub like_count: i32,
    #[default]
    pub comment_count: i32,
    pub hidden_at: Option<Timestamp>,
    pub deleted_at: Option<Timestamp>,
    pub purged_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl Video {
    /// Visible dans le fil : prête, ni masquée ni supprimée.
    pub fn is_publicly_visible(&self) -> bool {
        self.status == VideoStatus::Ready && self.hidden_at.is_none() && self.deleted_at.is_none()
    }
}

#[factory(Video)]
pub struct VideoFactory;

impl VideoFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Video> {
        create!(Video {
            public_id: laravel::str::uuid7(),
            user: User::factory(),
            caption: fake.sentence(),
            size_bytes: 1_000_000_i64,
        })
    }

    pub fn ready(self) -> Self {
        self.state(|video, _| {
            video
                .status(VideoStatus::Ready)
                .duration_ms(10_000)
                .width(720)
                .height(1280)
        })
    }

    pub fn failed(self) -> Self {
        self.state(|video, _| {
            video
                .status(VideoStatus::Failed)
                .failure_reason("unreadable video")
        })
    }

    pub fn hidden(self) -> Self {
        self.state(|video, _| video.hidden_at(laravel::now()))
    }

    pub fn deleted(self) -> Self {
        self.state(|video, _| video.deleted_at(laravel::now()))
    }
}
