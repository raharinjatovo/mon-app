use app::jobs::{ProcessVideo, mark_failed};
use app::media::paths::{VIDEOS_DISK, VideoPaths};
use app::models::{Video, VideoStatus};
use laravel::process::{self, Invocation, ProcessFake};
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;

const H264_PORTRAIT: &str = include_str!("fixtures/ffprobe/h264_portrait.json");
const HEVC: &str = include_str!("fixtures/ffprobe/hevc.json");
const GARBAGE: &str = include_str!("fixtures/ffprobe/garbage.txt");

const IPHONE_MESSAGE: &str = "Ce format vidéo (HEVC) n'est pas encore pris en charge. Sur iPhone : Réglages › Appareil photo › Formats › « Le plus compatible », puis filme à nouveau.";
const UNREADABLE_MESSAGE: &str = "Ce fichier n'est pas une vidéo lisible.";
const FAILED_MESSAGE: &str = "La préparation de la vidéo a échoué. Réessaie plus tard.";

/// Le faux ffmpeg ne crée aucun fichier : ce rappel écrit à sa place le dernier argument
/// (le fichier de sortie), comme le ferait le vrai programme.
fn fake_ffmpeg_output(invocation: &Invocation) -> process::FakeResult {
    let output = invocation
        .arguments()
        .last()
        .expect("ffmpeg reçoit un fichier de sortie");
    std::fs::write(output, b"fake-output").expect("le dossier temporaire du job existe");
    process::result()
}

fn fake_processes(ffprobe_output: &str) -> ProcessFake {
    process::fake()
        .with("ffprobe *", ffprobe_output)
        .with("ffmpeg *", fake_ffmpeg_output)
        .prevent_stray_processes()
}

/// Nombre de fois où le programme est lancé (les assertions du framework comparent la ligne de
/// commande entière, sans jokers).
fn runs_of(processes: &ProcessFake, program: &str) -> usize {
    processes.ran().iter().filter(|p| p.program() == program).count()
}

/// Crée une vidéo « en traitement » et son fichier `upload` sur le disque factice.
async fn processing_video() -> laravel::Result<(Video, FakeDisk, VideoPaths)> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let video = Video::factory().create().await?;
    let paths = VideoPaths::for_video(&video.public_id);
    disk.put(&paths.upload, "fake-upload").await?;
    Ok((video, disk, paths))
}

#[laravel::test]
async fn a_valid_h264_video_becomes_ready(_app: Application) -> laravel::Result<()> {
    let (video, disk, paths) = processing_video().await?;
    let _processes = fake_processes(H264_PORTRAIT);

    ProcessVideo {
        video_id: video.id as u64,
    }
    .handle()
    .await?;

    let video = Video::find_or_fail(video.id).await?;
    assert_eq!(video.status, VideoStatus::Ready);
    assert_eq!(video.width, Some(1080));
    assert_eq!(video.height, Some(1920));
    assert_eq!(video.duration_ms, Some(12_500));
    assert_eq!(video.size_bytes, "fake-output".len() as i64);
    disk.assert_exists(&paths.video).await;
    disk.assert_exists(&paths.poster).await;
    disk.assert_missing(&paths.upload).await;
    Ok(())
}

#[laravel::test]
async fn ffmpeg_is_called_with_faststart_and_no_metadata(_app: Application) -> laravel::Result<()> {
    let (video, _disk, _paths) = processing_video().await?;
    let processes = fake_processes(H264_PORTRAIT);

    ProcessVideo {
        video_id: video.id as u64,
    }
    .handle()
    .await?;

    processes.assert_ran_where(|p| {
        let args: Vec<_> = p.arguments().iter().map(|a| a.to_string_lossy().into_owned()).collect();
        p.program() == "ffmpeg"
            && args.contains(&"+faststart".to_string())
            && args.windows(2).any(|w| w[0] == "-map_metadata" && w[1] == "-1")
            && args.windows(2).any(|w| w[0] == "-protocol_whitelist" && w[1] == "file")
    });
    assert_eq!(runs_of(&processes, "ffmpeg"), 2, "un remux et une affiche");
    assert_eq!(runs_of(&processes, "ffprobe"), 1);
    Ok(())
}

#[laravel::test]
async fn a_hevc_video_fails_with_the_iphone_message(_app: Application) -> laravel::Result<()> {
    let (video, disk, paths) = processing_video().await?;
    let processes = fake_processes(HEVC);

    ProcessVideo {
        video_id: video.id as u64,
    }
    .handle()
    .await?;

    let video = Video::find_or_fail(video.id).await?;
    assert_eq!(video.status, VideoStatus::Failed);
    assert_eq!(video.failure_reason.as_deref(), Some(IPHONE_MESSAGE));
    disk.assert_missing(&paths.upload).await;
    assert_eq!(runs_of(&processes, "ffmpeg"), 0);
    Ok(())
}

#[laravel::test]
async fn an_unreadable_file_fails_cleanly(_app: Application) -> laravel::Result<()> {
    let (video, disk, paths) = processing_video().await?;
    let processes = fake_processes(GARBAGE);

    ProcessVideo {
        video_id: video.id as u64,
    }
    .handle()
    .await?;

    let video = Video::find_or_fail(video.id).await?;
    assert_eq!(video.status, VideoStatus::Failed);
    assert_eq!(video.failure_reason.as_deref(), Some(UNREADABLE_MESSAGE));
    disk.assert_missing(&paths.upload).await;
    assert_eq!(runs_of(&processes, "ffmpeg"), 0);
    Ok(())
}

#[laravel::test]
async fn a_deleted_video_is_not_processed(_app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let video = Video::factory().deleted().create().await?;
    let paths = VideoPaths::for_video(&video.public_id);
    disk.put(&paths.upload, "fake-upload").await?;
    let processes = fake_processes(H264_PORTRAIT);

    ProcessVideo {
        video_id: video.id as u64,
    }
    .handle()
    .await?;

    processes.assert_nothing_ran();
    let video = Video::find_or_fail(video.id).await?;
    assert_eq!(video.status, VideoStatus::Processing);
    Ok(())
}

#[laravel::test]
async fn an_ffmpeg_crash_is_retried(_app: Application) -> laravel::Result<()> {
    let (video, disk, paths) = processing_video().await?;
    let _processes = process::fake()
        .with("ffprobe *", H264_PORTRAIT)
        .with("ffmpeg *", process::result().exit_code(1).error_output("boom"))
        .prevent_stray_processes();

    let outcome = ProcessVideo {
        video_id: video.id as u64,
    }
    .handle()
    .await;

    assert!(
        outcome.is_err(),
        "l'erreur doit remonter pour déclencher une nouvelle tentative"
    );
    let video = Video::find_or_fail(video.id).await?;
    assert_eq!(video.status, VideoStatus::Processing);
    disk.assert_exists(&paths.upload).await;
    let scratch = std::env::temp_dir()
        .join("mon-app-media")
        .join(video.public_id.to_string());
    assert!(
        !scratch.exists(),
        "le dossier temporaire doit être supprimé même en cas d'erreur"
    );
    Ok(())
}

/// Le hook `failed()` du job appelle `mark_failed` : on teste cette fonction, car le framework
/// ne permet pas de construire un `Attempt` à la main pour appeler `failed()` directement.
#[laravel::test]
async fn giving_up_marks_the_video_failed_and_frees_the_upload(_app: Application) -> laravel::Result<()> {
    let (video, disk, paths) = processing_video().await?;

    mark_failed(video.id as u64, FAILED_MESSAGE).await?;

    let video = Video::find_or_fail(video.id).await?;
    assert_eq!(video.status, VideoStatus::Failed);
    assert_eq!(video.failure_reason.as_deref(), Some(FAILED_MESSAGE));
    disk.assert_missing(&paths.upload).await;
    Ok(())
}
