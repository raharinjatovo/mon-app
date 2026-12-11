use laravel::auth::{Auth, Authenticated};
use laravel::head::{self, Head, OgImage, OgType};
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::videos;
use crate::http::requests::StoreVideo;
use crate::http::resources::VideoResource;
use crate::jobs::ProcessVideo;
use crate::media::paths::{VIDEOS_DISK, VideoPaths};
use crate::models::{User, Video, VideoStatus};
use crate::policies::VideoPolicy;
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
        Ok(_) => {
            ProcessVideo {
                video_id: video.id as u64,
            }
            .dispatch()
            .await
        }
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

pub async fn show(auth: Auth<User>, mut video: Video) -> laravel::Result<Page> {
    let viewer = authorize_view(&auth, &video).await?;
    video.load(Video::user).await?;

    let resource = VideoResource::new(&video, &video.user, viewer.as_ref())?;

    // Les robots d'aperçu ne lancent pas JavaScript : les balises OpenGraph sont posées côté serveur,
    // et seulement pour une vidéo que le public peut voir (jamais pour une vidéo masquée ou en préparation).
    if video.is_publicly_visible() {
        let title = match resource.caption.as_deref() {
            Some(caption) if !caption.trim().is_empty() => caption.to_string(),
            _ => format!("Vidéo de {}", resource.author.name),
        };

        head::merge(
            Head::new()
                .exact_title(&title)
                .og_title(&title)
                .og_type(OgType::Other("video.other".to_string()))
                .og_image(OgImage::new(&resource.poster_url)),
        );
    }

    Ok(inertia::render("videos/Show", props! { "video" => resource }))
}

pub async fn stream(auth: Auth<User>, video: Video) -> laravel::Result<Response> {
    serve(&auth, &video, |paths| &paths.video, "video/mp4").await
}

pub async fn poster(auth: Auth<User>, video: Video) -> laravel::Result<Response> {
    serve(&auth, &video, |paths| &paths.poster, "image/jpeg").await
}

/// Refuse par un 404 (jamais 403 ni redirection) : on ne révèle pas qu'une vidéo existe.
async fn authorize_view(auth: &Auth<User>, video: &Video) -> laravel::Result<Option<User>> {
    let viewer = auth.user().await?;

    if !VideoPolicy::view(viewer.as_ref(), video) {
        return Err(laravel::abort(404));
    }

    Ok(viewer)
}

/// Envoie un fichier de la vidéo (Range géré par le framework). Pas prête : rien à envoyer.
async fn serve(
    auth: &Auth<User>,
    video: &Video,
    file: fn(&VideoPaths) -> &String,
    content_type: &'static str,
) -> laravel::Result<Response> {
    authorize_view(auth, video).await?;

    if video.status != VideoStatus::Ready {
        return Err(laravel::abort(404));
    }

    // Un cache partagé ne doit jamais garder une vidéo que le public ne peut pas voir.
    let cache_control = if video.is_publicly_visible() {
        "public, max-age=3600"
    } else {
        "private, no-store"
    };

    let paths = VideoPaths::for_video(&video.public_id);
    let disk = laravel::storage::disk(VIDEOS_DISK)?;

    // Fichier absent : 404 tout de suite, sans l'en-tête de cache public (personne ne doit le garder 1 h).
    if !disk.exists(file(&paths)).await? {
        return Err(laravel::abort(404));
    }

    let response = disk.response(file(&paths))?.content_type(content_type);

    Ok(response.with_header("cache-control", cache_control))
}
