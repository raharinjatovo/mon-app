use super::probe::ProbeReport;

pub const MAX_DURATION_MS: u64 = 90_000;
pub const MAX_SIDE_PX: u32 = 1920;

/// Raison pour laquelle une vidéo est refusée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    UnsupportedContainer(String),
    UnsupportedVideoCodec(String),
    UnsupportedAudioCodec(String),
    TooManyStreams,
    TooLong { duration_ms: u64 },
    TooLarge { width: u32, height: u32 },
}

impl Rejection {
    /// Message lisible, en français, à montrer à l'utilisateur.
    pub fn user_message(&self) -> String {
        match self {
            Rejection::UnsupportedContainer(_) => {
                "Ce fichier n'est pas un MP4 ou un MOV : seuls ces conteneurs sont pris en charge.".to_string()
            }
            Rejection::UnsupportedVideoCodec(codec) if is_hevc(codec) => {
                "Ce format vidéo (HEVC) n'est pas encore pris en charge. Sur iPhone : Réglages › Appareil photo › Formats › « Le plus compatible », puis filme à nouveau.".to_string()
            }
            Rejection::UnsupportedVideoCodec(_) => {
                "Ce format vidéo n'est pas pris en charge. Utilise une vidéo H.264 (MP4).".to_string()
            }
            Rejection::UnsupportedAudioCodec(_) => {
                "Le format audio de cette vidéo n'est pas pris en charge. Utilise une piste audio AAC.".to_string()
            }
            Rejection::TooManyStreams => {
                "Cette vidéo contient plusieurs pistes vidéo ou audio, ce qui n'est pas pris en charge.".to_string()
            }
            Rejection::TooLong { .. } => {
                format!("Cette vidéo est trop longue : la durée maximale est de {} secondes.", MAX_DURATION_MS / 1000)
            }
            Rejection::TooLarge { .. } => {
                format!("Cette vidéo est trop grande : le plus grand côté ne doit pas dépasser {MAX_SIDE_PX} pixels.")
            }
        }
    }
}

fn is_hevc(codec: &str) -> bool {
    matches!(codec, "hevc" | "h265")
}

/// Vérifie qu'une vidéo respecte les règles de la plateforme.
pub fn check(report: &ProbeReport) -> Result<(), Rejection> {
    // ffprobe choisit le démultiplexeur d'après le contenu : seul le conteneur MP4/MOV est accepté.
    if !report.format_name.starts_with("mov,mp4") {
        return Err(Rejection::UnsupportedContainer(report.format_name.clone()));
    }
    if report.video_codecs.len() > 1 || report.audio_codecs.len() > 1 {
        return Err(Rejection::TooManyStreams);
    }
    if let Some(codec) = report.video_codecs.iter().find(|codec| *codec != "h264") {
        return Err(Rejection::UnsupportedVideoCodec(codec.clone()));
    }
    if let Some(codec) = report.audio_codecs.iter().find(|codec| *codec != "aac") {
        return Err(Rejection::UnsupportedAudioCodec(codec.clone()));
    }
    if report.duration_ms > MAX_DURATION_MS {
        return Err(Rejection::TooLong {
            duration_ms: report.duration_ms,
        });
    }
    if report.width > MAX_SIDE_PX || report.height > MAX_SIDE_PX {
        return Err(Rejection::TooLarge {
            width: report.width,
            height: report.height,
        });
    }
    Ok(())
}

/// Instant de la capture d'affiche : 1 s, ou la moitié si la vidéo est plus courte.
pub fn poster_time_ms(duration_ms: u64) -> u64 {
    1000.min(duration_ms / 2)
}
