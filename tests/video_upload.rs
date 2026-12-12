use app::jobs::ProcessVideo;
use app::media::paths::{VIDEOS_DISK, VideoPaths};
use app::models::{User, Video, VideoStatus};
use laravel::http::client::Attachment;
use laravel::queue;
use laravel::storage::{self, FakeDisk};
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;

const STORAGE_MESSAGE: &str = "Tu as atteint ta limite de stockage (500 Mo).";
/// 500 Mo = 500 x 1024 x 1024 octets.
const STORAGE_LIMIT: i64 = 524_288_000;
const DAILY_MESSAGE: &str = "Tu as atteint la limite de 20 vidéos par jour.";

/// Nombre de fichiers présents (dans tous les sous-dossiers) sur le faux disque `videos`.
async fn stored_files(disk: &FakeDisk) -> usize {
    disk.all_files("")
        .try_collect::<Vec<String>>()
        .await
        .expect("la liste des fichiers se lit")
        .len()
}

/// Crée une vidéo de `user` pesant `total_bytes` (l'état — prête, échouée… — vient de `factory`).
async fn seed_videos(user: &User, total_bytes: i64, factory: fn() -> app::models::VideoFactory) -> laravel::Result<()> {
    factory()
        .for_(Video::user, user)
        .state(move |video, _| video.size_bytes(total_bytes))
        .create()
        .await?;
    Ok(())
}

#[laravel::test]
async fn guests_cannot_see_the_upload_form(app: Application) {
    app.get("/videos/create").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn a_user_can_see_the_upload_form(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/videos/create").acting_as(&user).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_upload(app: Application) {
    let disk = storage::fake(VIDEOS_DISK).unwrap();

    app.post("/videos")
        .attach("video", Attachment::from_path("tests/fixtures/tiny.mp4"))
        .await
        .assert_redirect_to("/login");

    assert_eq!(Video::query().count().await.unwrap(), 0);
    assert_eq!(stored_files(&disk).await, 0);
}

#[laravel::test]
async fn a_user_can_upload_a_video(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let queue = queue::fake();
    let user = User::factory().create().await?;

    let response = app
        .post("/videos")
        .acting_as(&user)
        .from("/videos/create")
        .form([("caption", "Mon premier reel")])
        .attach("video", Attachment::from_path("tests/fixtures/tiny.mp4"))
        .await;

    let video = Video::first_where(Video::user_id.eq(user.id as u64))
        .await?
        .expect("la ligne vidéo n'a pas été créée");
    response.assert_redirect_to(format!("/videos/{}", video.public_id));

    assert_eq!(video.user_id, user.id as u64);
    assert_eq!(video.status, VideoStatus::Processing);
    assert_eq!(video.caption.as_deref(), Some("Mon premier reel"));
    assert_eq!(
        video.size_bytes,
        std::fs::metadata("tests/fixtures/tiny.mp4")?.len() as i64
    );

    // Le fichier est stocké sous `{public_id}/upload`, jamais sous le nom du client.
    let paths = VideoPaths::for_video(&video.public_id);
    disk.assert_exists(&paths.upload).await;
    assert_eq!(stored_files(&disk).await, 1);

    // Le job part sur la file `media` (celle déclarée par `#[job(queue = "media")]`).
    queue.assert_pushed_times::<ProcessVideo>(1);
    queue.assert_pushed_where::<ProcessVideo>(|job| job.video_id == video.id as u64 && job.queue() == "media");

    Ok(())
}

#[laravel::test]
async fn a_text_file_renamed_mp4_is_rejected(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let queue = queue::fake();
    let user = User::factory().create().await?;

    app.post("/videos")
        .acting_as(&user)
        .from("/videos/create")
        .attach("video", Attachment::from_data(b"hello".to_vec(), "clip.mp4"))
        .await
        .assert_invalid(&["video"]);

    assert_eq!(Video::query().count().await?, 0);
    assert_eq!(stored_files(&disk).await, 0);
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn a_file_over_15_mb_is_rejected(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let queue = queue::fake();
    let user = User::factory().create().await?;

    // Un vrai en-tête MP4 (reconnu par le contenu), gonflé de zéros jusqu'à 15 361 Ko.
    let mut content = std::fs::read("tests/fixtures/tiny.mp4")?;
    content.resize(15_361 * 1024, 0);

    let response = app
        .post("/videos")
        .acting_as(&user)
        .from("/videos/create")
        .attach("video", Attachment::from_data(content, "big.mp4"))
        .await;

    // 413 si la limite du serveur coupe avant la validation, 422 si c'est la règle `max_kilobytes`.
    let status = response.status().as_u16();
    assert!(
        status == 413 || status == 422 || status == 302,
        "statut inattendu : {status}"
    );
    if status == 302 {
        response.assert_redirect_back_with_errors(&["video"]);
    }

    assert_eq!(Video::query().count().await?, 0);
    assert_eq!(stored_files(&disk).await, 0);
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn a_caption_over_300_chars_is_rejected(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(VIDEOS_DISK)?;
    let user = User::factory().create().await?;
    let caption = "a".repeat(301);

    app.post("/videos")
        .acting_as(&user)
        .from("/videos/create")
        .form([("caption", caption.as_str())])
        .attach("video", Attachment::from_path("tests/fixtures/tiny.mp4"))
        .await
        .assert_invalid(&["caption"]);

    assert_eq!(Video::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_storage_quota_is_enforced(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let queue = queue::fake();
    let user = User::factory().create().await?;
    seed_videos(&user, STORAGE_LIMIT - 1000, || Video::factory().ready()).await?;

    app.post("/videos")
        .acting_as(&user)
        .from("/videos/create")
        .attach("video", Attachment::from_path("tests/fixtures/tiny.mp4"))
        .await
        .assert_invalid_messages(&[("video", STORAGE_MESSAGE)]);

    assert_eq!(Video::query().count().await?, 1);
    assert_eq!(stored_files(&disk).await, 0);
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn a_total_exactly_at_the_storage_limit_is_accepted(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(VIDEOS_DISK)?;
    let _queue = queue::fake();
    let user = User::factory().create().await?;
    let size = std::fs::metadata("tests/fixtures/tiny.mp4")?.len() as i64;
    seed_videos(&user, STORAGE_LIMIT - size, || Video::factory().ready()).await?;

    app.post("/videos")
        .acting_as(&user)
        .from("/videos/create")
        .attach("video", Attachment::from_path("tests/fixtures/tiny.mp4"))
        .await
        .assert_redirect();

    assert_eq!(Video::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn one_byte_over_the_storage_limit_is_refused(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let queue = queue::fake();
    let user = User::factory().create().await?;
    let size = std::fs::metadata("tests/fixtures/tiny.mp4")?.len() as i64;
    seed_videos(&user, STORAGE_LIMIT - size + 1, || Video::factory().ready()).await?;

    app.post("/videos")
        .acting_as(&user)
        .from("/videos/create")
        .attach("video", Attachment::from_path("tests/fixtures/tiny.mp4"))
        .await
        .assert_invalid_messages(&[("video", STORAGE_MESSAGE)]);

    assert_eq!(Video::query().count().await?, 1);
    assert_eq!(stored_files(&disk).await, 0);
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn the_storage_quota_is_per_user(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(VIDEOS_DISK)?;
    let _queue = queue::fake();
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    seed_videos(&other, STORAGE_LIMIT + 1000, || Video::factory().ready()).await?;

    app.post("/videos")
        .acting_as(&user)
        .from("/videos/create")
        .attach("video", Attachment::from_path("tests/fixtures/tiny.mp4"))
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn failed_videos_do_not_count_toward_storage(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(VIDEOS_DISK)?;
    let _queue = queue::fake();
    let user = User::factory().create().await?;
    seed_videos(&user, STORAGE_LIMIT + 1000, || Video::factory().failed()).await?;

    app.post("/videos")
        .acting_as(&user)
        .from("/videos/create")
        .attach("video", Attachment::from_path("tests/fixtures/tiny.mp4"))
        .await
        .assert_redirect();

    assert_eq!(Video::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn the_daily_limit_is_enforced(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let queue = queue::fake();
    let user = User::factory().create().await?;
    for _ in 0..20 {
        Video::factory().for_(Video::user, &user).create().await?;
    }

    app.post("/videos")
        .acting_as(&user)
        .from("/videos/create")
        .attach("video", Attachment::from_path("tests/fixtures/tiny.mp4"))
        .await
        .assert_invalid_messages(&[("video", DAILY_MESSAGE)]);

    assert_eq!(Video::query().count().await?, 20);
    assert_eq!(stored_files(&disk).await, 0);
    queue.assert_nothing_pushed();

    Ok(())
}
