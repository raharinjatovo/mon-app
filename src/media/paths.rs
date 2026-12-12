//! Seul endroit qui connaît la disposition des fichiers d'une vidéo sur le disque.
//! Les chemins sont relatifs au disque `videos` et dérivés du seul `public_id`,
//! jamais d'un nom de fichier fourni par le client.

use laravel::str::Uuid;

/// Nom du disque (déclaré dans `config/filesystems.rs`) qui contient toutes les vidéos.
pub const VIDEOS_DISK: &str = "videos";

/// Les trois fichiers d'une vidéo : l'envoi brut, la vidéo transcodée et l'affiche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPaths {
    pub upload: String,
    pub video: String,
    pub poster: String,
}

impl VideoPaths {
    pub fn for_video(public_id: &Uuid) -> VideoPaths {
        VideoPaths {
            upload: format!("{public_id}/upload"),
            video: format!("{public_id}/video.mp4"),
            poster: format!("{public_id}/poster.jpg"),
        }
    }
}
