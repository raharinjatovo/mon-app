use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::http::handlers::videos;
use crate::models::{User, Video, VideoStatus};

/// L'auteur tel que le navigateur le voit : jamais son e-mail.
#[derive(Debug, Serialize)]
pub struct AuthorResource {
    pub id: u64,
    pub name: String,
}

/// La vidéo telle que le navigateur la voit (page vidéo et fil).
#[derive(Debug, Serialize)]
pub struct VideoResource {
    pub public_id: Uuid,
    pub caption: Option<String>,
    pub status: VideoStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure_reason: Option<String>,
    pub duration_ms: Option<i32>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub author: AuthorResource,
    pub stream_url: String,
    pub poster_url: String,
    pub created_at: Timestamp,
}

impl VideoResource {
    /// `viewer` sert à décider si `failure_reason` est visible : seulement pour l'auteur et les admins.
    pub fn new(video: &Video, author: &User, viewer: Option<&User>) -> laravel::Result<Self> {
        let sees_reason = viewer.is_some_and(|viewer| viewer.is_admin || viewer.id == video.user_id);

        Ok(Self {
            public_id: video.public_id,
            caption: video.caption.clone(),
            status: video.status,
            failure_reason: if sees_reason {
                video.failure_reason.clone()
            } else {
                None
            },
            duration_ms: video.duration_ms,
            width: video.width,
            height: video.height,
            author: AuthorResource {
                id: author.id,
                name: author.name.clone(),
            },
            stream_url: route!(videos::stream, video)?,
            poster_url: route!(videos::poster, video)?,
            created_at: video.created_at,
        })
    }
}
