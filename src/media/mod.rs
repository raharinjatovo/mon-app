//! Cœur « vidéo » : lecture du rapport ffprobe, règles de validation (purs : aucun
//! processus, réseau ou base), disposition des fichiers sur le disque et enveloppes ffmpeg.

pub mod ffmpeg;
pub mod paths;
pub mod probe;
pub mod rules;
