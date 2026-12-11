use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::http::resources::VideoResource;
use crate::models::User;
use crate::queries::feed;

#[laravel::query]
pub struct FeedQuery {
    cursor: Option<String>,
}

/// Ce que reçoivent la page `Feed` et le JSON `/feed` : les vidéos et le curseur de la suite.
#[derive(Serialize)]
struct FeedPage {
    videos: Vec<VideoResource>,
    next_cursor: Option<String>,
}

pub async fn index(auth: Auth<User>, Query(query): Query<FeedQuery>) -> laravel::Result<Page> {
    let page = build(&auth, query.cursor).await?;

    Ok(inertia::render(
        "Feed",
        props! { "videos" => page.videos, "next_cursor" => page.next_cursor },
    ))
}

pub async fn json(auth: Auth<User>, Query(query): Query<FeedQuery>) -> laravel::Result<Response> {
    let page = build(&auth, query.cursor).await?;

    // Réponse propre au visiteur (cookies, session) : aucun cache partagé ne doit la garder.
    Ok(Json(page).with_header("cache-control", "private, no-store"))
}

/// Chemin commun à la page et au JSON.
async fn build(auth: &Auth<User>, cursor: Option<String>) -> laravel::Result<FeedPage> {
    let viewer = auth.user().await?;
    let paginator = feed::recent(cursor).await?;
    let next_cursor = paginator.next_cursor();

    let videos = paginator
        .items()
        .iter()
        .map(|video| VideoResource::new(video, &video.user, viewer.as_ref()))
        .collect::<laravel::Result<Vec<_>>>()?;

    Ok(FeedPage { videos, next_cursor })
}
