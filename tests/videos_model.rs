use app::media::paths::{VIDEOS_DISK, VideoPaths};
use app::models::{User, Video, VideoStatus};
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_new_video_is_processing_and_not_visible(_app: Application) -> laravel::Result<()> {
    let video = Video::factory().create().await?;

    assert_eq!(video.status, VideoStatus::Processing);
    assert!(!video.is_publicly_visible());
    assert_eq!(video.like_count, 0);
    assert_eq!(video.comment_count, 0);
    Ok(())
}

#[laravel::test]
async fn a_ready_video_is_visible(_app: Application) -> laravel::Result<()> {
    let video = Video::factory().ready().create().await?;

    assert_eq!(video.status, VideoStatus::Ready);
    assert!(video.is_publicly_visible());
    Ok(())
}

#[laravel::test]
async fn hidden_or_deleted_ready_videos_are_not_visible(_app: Application) -> laravel::Result<()> {
    let hidden = Video::factory().ready().hidden().create().await?;
    let deleted = Video::factory().ready().deleted().create().await?;
    let failed = Video::factory().failed().create().await?;

    assert!(!hidden.is_publicly_visible());
    assert!(!deleted.is_publicly_visible());
    assert!(!failed.is_publicly_visible());
    assert!(failed.failure_reason.is_some());
    Ok(())
}

#[laravel::test]
async fn public_ids_are_unique_uuids(_app: Application) -> laravel::Result<()> {
    let first = Video::factory().create().await?;
    let second = Video::factory().create().await?;

    assert_ne!(first.public_id, second.public_id);
    Ok(())
}

#[test]
fn paths_never_use_client_names() {
    let id = laravel::str::uuid7();
    let paths = VideoPaths::for_video(&id);

    assert_eq!(paths.upload, format!("{id}/upload"));
    assert_eq!(paths.video, format!("{id}/video.mp4"));
    assert_eq!(paths.poster, format!("{id}/poster.jpg"));
}

#[laravel::test]
async fn a_user_with_videos_cannot_be_deleted(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    Video::factory().for_(Video::user, &user).create().await?;

    assert!(user.delete().await.is_err());
    Ok(())
}

#[laravel::test]
async fn the_videos_disk_is_configured(_app: Application) {
    assert!(storage::disk(VIDEOS_DISK).is_ok());
}
