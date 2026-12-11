use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::videos;
use crate::http::requests::StoreVideo;
use crate::jobs::ProcessVideo;
use crate::media::paths::{VIDEOS_DISK, VideoPaths};
use crate::models::{User, Video};
use crate::queries::quota;

pub async fn create() -> Page {
    inertia::render("videos/Create", props! {})
}

pub async fn store(user: Authenticated<User>, Valid(form): Valid<StoreVideo>) -> laravel::Result<Redirect> {
    let user_id = user.id as u64;
    let size = form.video.size();

    if quota::bytes_used(user_id).await? + size > quota::STORAGE_LIMIT_BYTES {
        invalid!(video => "Tu as atteint ta limite de stockage (500 Mo).");
    }
    if quota::uploads_last_24h(user_id).await? >= quota::DAILY_UPLOAD_LIMIT {
        invalid!(video => "Tu as atteint la limite de 20 vidéos par jour.");
    }

    let video = create!(Video {
        public_id: laravel::str::uuid7(),
        user: &*user,
        caption: form.caption,
        size_bytes: size as i64,
    })
    .await?;

    // Le nom sur le disque ne vient que du `public_id`, jamais du nom envoyé par le client.
    let paths = VideoPaths::for_video(&video.public_id);
    let stored = form
        .video
        .store_as(video.public_id.to_string(), "upload")
        .disk(VIDEOS_DISK)
        .await;

    let dispatched = match stored {
        Ok(_) => ProcessVideo { video_id: video.id as u64 }.dispatch().await,
        Err(error) => Err(error),
    };

    // Si le fichier ou le job a échoué, on ne laisse pas une ligne `processing` sans traitement.
    if let Err(error) = dispatched {
        let _ = laravel::storage::disk(VIDEOS_DISK)?.delete(&paths.upload).await;
        video.delete().await?;
        return Err(error);
    }

    Ok(redirect!(videos::show, &video))
}

pub async fn show(video: Video) -> Page {
    inertia::render("videos/Show", props! { "id" => video.public_id.to_string() })
}