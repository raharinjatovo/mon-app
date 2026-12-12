use std::path::{Path, PathBuf};

use laravel::model::update;
use laravel::queue::{Queueable, job};
use laravel::storage::{self, Bytes, Disk};
use laravel::str::Uuid;
use laravel::stream::{Stream, TryStreamExt, try_stream};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::media::paths::{VIDEOS_DISK, VideoPaths};
use crate::media::probe::ProbeReport;
use crate::media::{ffmpeg, rules};
use crate::models::{Video, VideoStatus};

const UNREADABLE_MESSAGE: &str = "Ce fichier n'est pas une vidéo lisible.";
const GIVE_UP_MESSAGE: &str = "La préparation de la vidéo a échoué. Réessaie plus tard.";

/// Dossier de travail d'un job : `<temp>/mon-app-media/<public_id>/`.
///
/// ffmpeg ne travaille que sur de vrais fichiers locaux ; le disque `videos` (local, S3…) n'est
/// touché que par l'API de stockage. Le dossier est supprimé quand la valeur est détruite
/// (`Drop`), donc à la sortie de `handle` par n'importe quel chemin : succès, refus, erreur
/// avec `?`, ou annulation par le délai maximal du job.
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn create(public_id: &Uuid) -> std::io::Result<Self> {
        let path = std::env::temp_dir().join("mon-app-media").join(public_id.to_string());
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path)?;
        Ok(Self(path))
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Copie un fichier du disque vers un fichier local, par morceaux (jamais en entier en mémoire).
async fn download(disk: &Disk, path: &str, destination: &Path) -> laravel::Result<()> {
    let mut file = disk.read_stream(path).await?;
    let mut output = tokio::fs::File::create(destination).await?;

    while let Some(chunk) = file.stream.try_next().await? {
        output.write_all(&chunk).await?;
    }
    output.flush().await?;

    Ok(())
}

/// Copie un fichier local vers le disque, par morceaux de 64 Kio.
async fn upload(disk: &Disk, path: &str, source: &Path) -> laravel::Result<()> {
    let file = tokio::fs::File::open(source).await?;

    disk.write_stream(path, chunks_of(file)).await
}

/// Lit un fichier local morceau par morceau (64 Kio) sous forme de flux d'octets.
fn chunks_of(mut file: tokio::fs::File) -> impl Stream<Item = std::io::Result<Bytes>> + Send + 'static {
    try_stream! {
        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            let read = file.read(&mut buffer).await?;
            if read == 0 {
                break;
            }
            yield Bytes::copy_from_slice(&buffer[..read]);
        }
    }
}

/// Supprime un fichier du disque sans jamais échouer : une erreur est journalisée, pas renvoyée.
///
/// Sert au nettoyage, où un échec de suppression ne doit ni faire perdre l'erreur d'origine ni
/// relancer le job en boucle.
async fn delete_quietly(disk: &Disk, path: &str) {
    if let Err(error) = disk.delete(path).await {
        tracing::warn!(path, %error, "could not delete a video file during cleanup");
    }
}

/// Passe la vidéo en `failed` avec une raison lisible, puis supprime l'envoi brut (le quota est
/// libéré) ainsi que la vidéo et l'affiche déjà copiées, s'il y en a. Ne fait rien si la vidéo
/// n'existe plus ou n'est plus en cours de traitement.
///
/// Le nettoyage vient après la mise à jour du statut et ne renvoie jamais d'erreur.
pub async fn mark_failed(video_id: u64, reason: &str) -> laravel::Result<()> {
    let Some(mut video) = Video::find(video_id as i64).await? else {
        return Ok(());
    };
    if video.status != VideoStatus::Processing {
        return Ok(());
    }

    let paths = VideoPaths::for_video(&video.public_id);
    update!(video {
        status: VideoStatus::Failed,
        failure_reason: Some(reason.to_string()),
    })
    .await?;

    match storage::disk(VIDEOS_DISK) {
        Ok(disk) => {
            for path in [&paths.upload, &paths.video, &paths.poster] {
                delete_quietly(&disk, path).await;
            }
        }
        Err(error) => tracing::warn!(%error, "videos disk unavailable, cleanup skipped"),
    }

    Ok(())
}

#[derive(Queueable)]
pub struct ProcessVideo {
    pub video_id: u64,
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()], timeout = 3.minutes(), queue = "media")]
impl ProcessVideo {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(video) = Video::find(self.video_id as i64).await? else {
            return Ok(());
        };
        if video.deleted_at.is_some() {
            return Ok(());
        }

        let disk = storage::disk(VIDEOS_DISK)?;
        let paths = VideoPaths::for_video(&video.public_id);

        // Message livré deux fois : si la vidéo est déjà prête ou en échec, il n'y a plus rien à
        // faire, sauf retirer un éventuel envoi brut resté en place.
        if video.status != VideoStatus::Processing {
            delete_quietly(&disk, &paths.upload).await;
            return Ok(());
        }

        let scratch = ScratchDir::create(&video.public_id)?;
        let (source, remuxed, poster) = (
            scratch.file("upload"),
            scratch.file("video.mp4"),
            scratch.file("poster.jpg"),
        );

        download(&disk, &paths.upload, &source).await?;

        // Un JSON illisible ou une règle non respectée est définitif : pas de nouvelle tentative.
        let json = ffmpeg::probe(&source).await?;
        let verdict = ProbeReport::from_ffprobe_json(&json)
            .map_err(|_| UNREADABLE_MESSAGE.to_string())
            .and_then(|report| {
                rules::check(&report)
                    .map(|()| report)
                    .map_err(|rejection| rejection.user_message())
            });
        let report = match verdict {
            Ok(report) => report,
            Err(reason) => return mark_failed(self.video_id, &reason).await,
        };

        // Une erreur d'ffmpeg remonte : le job sera retenté.
        ffmpeg::remux_faststart(&source, &remuxed).await?;
        ffmpeg::extract_poster(&source, &poster, rules::poster_time_ms(report.duration_ms)).await?;
        upload(&disk, &paths.video, &remuxed).await?;
        upload(&disk, &paths.poster, &poster).await?;
        let size_bytes = disk.size(&paths.video).await? as i64;

        // La vidéo a pu être supprimée pendant le traitement : on relit avant de la publier.
        let current = Video::find(self.video_id as i64).await?;
        let Some(mut video) = current.filter(|video| video.deleted_at.is_none()) else {
            disk.delete(&paths.video).await?;
            disk.delete(&paths.poster).await?;
            return Ok(());
        };

        update!(video {
            status: VideoStatus::Ready,
            failure_reason: None,
            duration_ms: Some(report.duration_ms as i32),
            width: Some(report.width as i32),
            height: Some(report.height as i32),
            size_bytes,
        })
        .await?;
        disk.delete(&paths.upload).await?;

        Ok(())
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        tracing::error!(video_id = self.video_id, %error, "video processing gave up");

        mark_failed(self.video_id, GIVE_UP_MESSAGE).await
    }
}
