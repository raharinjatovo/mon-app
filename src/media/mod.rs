//! Cœur « vidéo » : lecture du rapport ffprobe, règles de validation (purs : aucun
//! processus, réseau ou base) et disposition des fichiers sur le disque.

pub mod paths;
pub mod probe;
pub mod rules;
