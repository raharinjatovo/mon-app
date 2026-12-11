use app::models::{User, Video, VideoFactory};
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::Value;
use std::sync::{Arc, Mutex};

/// Une vidéo prête créée il y a `minutes_ago` minutes (plus le nombre est grand, plus elle est ancienne).
async fn ready_video(author: &User, minutes_ago: i64) -> laravel::Result<Video> {
    at(
        Video::factory().ready(),
        author,
        laravel::now().minus(minutes_ago.minutes()).timestamp(),
    )
    .create()
    .await
}

fn at(factory: VideoFactory, author: &User, created_at: Timestamp) -> VideoFactory {
    factory
        .for_(Video::user, author)
        .state(move |video, _| video.created_at(created_at))
}

/// Lit une page du fil JSON, avec ou sans curseur.
async fn feed(app: &Application, cursor: Option<&str>) -> Value {
    let url = match cursor {
        Some(cursor) => format!("/feed?cursor={cursor}"),
        None => "/feed".to_string(),
    };
    app.get(url).await.assert_ok().json()
}

fn public_ids(page: &Value) -> Vec<String> {
    page["videos"]
        .as_array()
        .expect("videos is an array")
        .iter()
        .map(|video| video["public_id"].as_str().expect("public_id is a string").to_string())
        .collect()
}

fn next_cursor(page: &Value) -> Option<String> {
    page["next_cursor"].as_str().map(str::to_string)
}

/// Base64 « URL-safe » sans remplissage : le format des curseurs, pour fabriquer des curseurs truqués.
fn base64url(text: &str) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut encoded = String::new();
    for chunk in text.as_bytes().chunks(3) {
        let block = chunk
            .iter()
            .enumerate()
            .fold(0u32, |block, (i, byte)| block | (*byte as u32) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            encoded.push(ALPHABET[(block >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    encoded
}

#[laravel::test]
async fn the_feed_shows_only_visible_videos_newest_first(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let oldest = ready_video(&author, 30).await?;
    let newest = ready_video(&author, 10).await?;
    let middle = ready_video(&author, 20).await?;

    // Invisibles : en traitement, échouée, masquée, supprimée.
    Video::factory().for_(Video::user, &author).create().await?;
    Video::factory().failed().for_(Video::user, &author).create().await?;
    Video::factory()
        .ready()
        .hidden()
        .for_(Video::user, &author)
        .create()
        .await?;
    Video::factory()
        .ready()
        .deleted()
        .for_(Video::user, &author)
        .create()
        .await?;

    let page = feed(&app, None).await;

    assert_eq!(
        public_ids(&page),
        [newest.public_id, middle.public_id, oldest.public_id].map(|id| id.to_string())
    );
    assert_eq!(next_cursor(&page), None);
    assert_eq!(page["videos"][0]["author"]["name"], author.name.as_str());
    Ok(())
}

#[laravel::test]
async fn the_feed_is_paginated_by_ten(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    for minutes_ago in 1..=25 {
        ready_video(&author, minutes_ago).await?;
    }

    let first = feed(&app, None).await;
    assert_eq!(public_ids(&first).len(), 10);
    let cursor = next_cursor(&first).expect("a second page exists");

    let second = feed(&app, Some(&cursor)).await;
    assert_eq!(public_ids(&second).len(), 10);
    let cursor = next_cursor(&second).expect("a third page exists");

    let third = feed(&app, Some(&cursor)).await;
    assert_eq!(public_ids(&third).len(), 5);
    assert_eq!(next_cursor(&third), None);
    Ok(())
}

#[laravel::test]
async fn new_videos_do_not_cause_duplicates_or_gaps(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    for minutes_ago in 10..=29 {
        ready_video(&author, minutes_ago).await?;
    }

    let first = feed(&app, None).await;
    let cursor = next_cursor(&first).expect("a second page exists");

    // Trois vidéos plus récentes arrivent pendant que le visiteur lit : avec des numéros de page,
    // tout glisserait de trois rangs et la page 2 répéterait trois vidéos de la page 1.
    for minutes_ago in 1..=3 {
        ready_video(&author, minutes_ago).await?;
    }

    let second = feed(&app, Some(&cursor)).await;

    let seen_first = public_ids(&first);
    let seen_second = public_ids(&second);
    assert!(seen_second.iter().all(|id| !seen_first.contains(id)), "no duplicate");

    let mut all = seen_first;
    all.extend(seen_second);
    let expected: Vec<String> = Video::query()
        .filter(Video::created_at.lt(laravel::now().minus(5.minutes()).timestamp()))
        .order_by(Video::created_at.desc())
        .order_by(Video::id.desc())
        .get()
        .await?
        .iter()
        .map(|video| video.public_id.to_string())
        .collect();
    assert_eq!(expected.len(), 20);
    assert_eq!(all, expected, "the 20 oldest videos, in order, with no gap");
    assert_eq!(next_cursor(&second), None);
    Ok(())
}

#[laravel::test]
async fn two_videos_with_the_same_timestamp_are_both_listed(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let same_instant = laravel::now().minus(1.hour()).timestamp();

    // 12 vidéos au même instant : la frontière entre les pages tombe au milieu d'elles.
    let mut created = Vec::new();
    for _ in 0..12 {
        created.push(at(Video::factory().ready(), &author, same_instant).create().await?);
    }

    let first = feed(&app, None).await;
    let second = feed(&app, next_cursor(&first).as_deref()).await;

    let mut listed = public_ids(&first);
    listed.extend(public_ids(&second));
    listed.sort();
    let mut expected: Vec<String> = created.iter().map(|video| video.public_id.to_string()).collect();
    expected.sort();

    assert_eq!(listed, expected, "all twelve, each once");
    assert_eq!(next_cursor(&second), None);
    Ok(())
}

#[laravel::test]
async fn an_invalid_cursor_returns_the_first_page_or_400(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    for minutes_ago in 1..=12 {
        ready_video(&author, minutes_ago).await?;
    }
    let first = feed(&app, None).await;

    let wrong_types = base64url(r#"{"created_at":"not a date","id":"abc","_pointsToNextItems":true}"#);
    let wrong_shape = base64url(r#"{"hello":"world"}"#);
    let not_json = base64url("this is not json");
    let array = base64url("[1,2,3]");
    let nulls = base64url(r#"{"created_at":null,"id":null,"_pointsToNextItems":true}"#);
    let giant = "A".repeat(5000);

    let cursors = [
        "random%20text",
        "",
        "%25%25",
        "....",
        "--",
        wrong_types.as_str(),
        wrong_shape.as_str(),
        not_json.as_str(),
        array.as_str(),
        nulls.as_str(),
        giant.as_str(),
    ];

    for cursor in cursors {
        let response = app.get(format!("/feed?cursor={cursor}")).await;
        let status = response.status().as_u16();
        assert!(status == 200 || status == 400, "cursor {cursor:?} gave status {status}");

        if status == 200 {
            assert_eq!(
                public_ids(&response.json()),
                public_ids(&first),
                "cursor {cursor:?} gives the first page"
            );
        }
    }
    Ok(())
}

#[laravel::test]
async fn the_feed_hides_the_author_email_and_is_not_publicly_cacheable(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    ready_video(&author, 1).await?;

    let json = app.get("/feed").await;
    json.assert_ok().assert_header("cache-control", "private, no-store");
    assert!(!json.text().contains(&author.email));

    let page = app.get("/").await;
    page.assert_ok();
    assert!(!page.text().contains(&author.email));
    Ok(())
}

#[laravel::test]
async fn the_home_page_is_the_feed(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let first = ready_video(&author, 2).await?;
    let second = ready_video(&author, 1).await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Feed")
        .equals("videos.0.public_id", second.public_id.to_string())
        .equals("videos.1.public_id", first.public_id.to_string())
        .has_count("videos", 2)
        .has("next_cursor");
    Ok(())
}

#[laravel::test]
async fn the_feed_loads_authors_in_one_query(app: Application) -> laravel::Result<()> {
    for minutes_ago in 1..=10 {
        let author = User::factory().create().await?;
        ready_video(&author, minutes_ago).await?;
    }

    // On compte les requêtes sur `users` pendant la lecture du fil : une seule, pas une par vidéo.
    let author_queries = Arc::new(Mutex::new(0));
    let counter = Arc::clone(&author_queries);
    db::listen(move |query| {
        if query.sql.contains("\"users\"") {
            *counter.lock().unwrap() += 1;
        }
    });

    let page = feed(&app, None).await;

    assert_eq!(public_ids(&page).len(), 10);
    assert_eq!(*author_queries.lock().unwrap(), 1);
    Ok(())
}
