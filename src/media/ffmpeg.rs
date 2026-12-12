//! Enveloppes autour des programmes `ffprobe` et `ffmpeg`.
//!
//! Chaque fonction reçoit des chemins de fichiers **locaux** (jamais des chemins du disque
//! `videos`) et passe les arguments un par un, sans shell. `-protocol_whitelist file` empêche
//! ffmpeg d'ouvrir autre chose qu'un fichier local (pas de `http:`, `concat:`…), même si le
//! contenu du fichier envoyé le demande. `-f mov` impose en plus le démultiplexeur MP4/MOV : sans
//! lui, ffmpeg devine le format d'après le contenu et un faux « MP4 » pourrait être lu comme une
//! playlist qui référence d'autres fichiers locaux.

use std::ffi::OsString;
use std::path::Path;

use laravel::prelude::*;
use laravel::process::Process;

/// Lit les métadonnées d'un fichier et renvoie le JSON de `ffprobe`.
///
/// Un code de sortie non nul n'est pas une erreur ici : ffprobe l'utilise quand le fichier n'est
/// pas un média lisible. On renvoie alors sa sortie (vide), que l'appelant traitera comme « pas
/// une vidéo ». Seuls un programme introuvable ou un dépassement de 30 s remontent en erreur.
pub async fn probe(path: &Path) -> laravel::Result<String> {
    let result = Process::new(command(
        &[
            "ffprobe",
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            "-f",
            "mov",
        ],
        &[path],
    ))
    .timeout(30.seconds())
    .run()
    .await?;

    Ok(result.output().into_owned())
}

/// Copie les pistes (sans ré-encoder), retire les métadonnées et place l'index en tête du fichier
/// pour que la lecture démarre avant la fin du téléchargement.
pub async fn remux_faststart(src: &Path, dst: &Path) -> laravel::Result<()> {
    let mut args = command(
        &[
            "ffmpeg",
            "-nostdin",
            "-y",
            "-protocol_whitelist",
            "file",
            "-f",
            "mov",
            "-i",
        ],
        &[src],
    );
    args.extend(
        [
            "-map",
            "0:v:0",
            "-map",
            "0:a:0?",
            "-c",
            "copy",
            "-map_metadata",
            "-1",
            "-movflags",
            "+faststart",
        ]
        .map(OsString::from),
    );
    args.push(dst.into());

    Process::new(args)
        .timeout(60.seconds())
        .run()
        .await?
        .ensure_successful()?;

    Ok(())
}

/// Extrait une image JPEG de 480 px de haut à l'instant `at_ms` (en millisecondes).
pub async fn extract_poster(src: &Path, dst: &Path, at_ms: u64) -> laravel::Result<()> {
    let seek = format!("{}.{:03}", at_ms / 1000, at_ms % 1000);

    let mut args = command(
        &[
            "ffmpeg",
            "-nostdin",
            "-y",
            "-protocol_whitelist",
            "file",
            "-ss",
            &seek,
            "-f",
            "mov",
            "-i",
        ],
        &[src],
    );
    args.extend(["-frames:v", "1", "-vf", "scale=-2:480"].map(OsString::from));
    args.push(dst.into());

    Process::new(args)
        .timeout(60.seconds())
        .run()
        .await?
        .ensure_successful()?;

    Ok(())
}

/// Assemble une liste d'arguments : d'abord des textes, puis des chemins.
fn command(texts: &[&str], paths: &[&Path]) -> Vec<OsString> {
    let mut args: Vec<OsString> = texts.iter().map(OsString::from).collect();
    args.extend(paths.iter().map(OsString::from));
    args
}
