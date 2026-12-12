use serde::Deserialize;
use thiserror::Error;

/// Ce qu'on retient de la sortie JSON de `ffprobe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeReport {
    /// Conteneur détecté par ffprobe (`format.format_name`), par exemple `mov,mp4,m4a,3gp,3g2,mj2`.
    pub format_name: String,
    pub duration_ms: u64,
    pub width: u32,
    pub height: u32,
    pub video_codecs: Vec<String>,
    pub audio_codecs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ProbeError {
    #[error("la sortie de ffprobe n'est pas un JSON valide")]
    InvalidJson,
    #[error("la durée de la vidéo est absente ou illisible")]
    MissingDuration,
    #[error("aucune piste vidéo trouvée")]
    NoVideoStream,
    #[error("les dimensions de la vidéo sont absentes ou nulles")]
    MissingDimensions,
}

#[derive(Deserialize)]
struct RawProbe {
    #[serde(default)]
    streams: Vec<RawStream>,
    format: Option<RawFormat>,
}

#[derive(Deserialize)]
struct RawStream {
    codec_type: Option<String>,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    #[serde(default)]
    side_data_list: Vec<RawSideData>,
    tags: Option<RawTags>,
}

#[derive(Deserialize)]
struct RawSideData {
    rotation: Option<f64>,
}

#[derive(Deserialize)]
struct RawTags {
    rotate: Option<String>,
}

#[derive(Deserialize)]
struct RawFormat {
    duration: Option<String>,
    format_name: Option<String>,
}

impl RawStream {
    /// Rotation d'affichage en degrés : matrice d'affichage (`side_data_list`) d'abord, sinon
    /// l'ancienne étiquette `tags.rotate`.
    fn rotation(&self) -> f64 {
        self.side_data_list
            .iter()
            .find_map(|data| data.rotation)
            .or_else(|| {
                self.tags
                    .as_ref()
                    .and_then(|tags| tags.rotate.as_deref())
                    .and_then(|rotate| rotate.trim().parse().ok())
            })
            .filter(|degrees: &f64| degrees.is_finite())
            .unwrap_or(0.0)
    }

    /// Vrai quand l'image est affichée tournée d'un quart de tour (±90° ou ±270°).
    fn is_quarter_turn(&self) -> bool {
        let degrees = (self.rotation().round() as i64).rem_euclid(360);
        degrees == 90 || degrees == 270
    }
}

impl ProbeReport {
    /// Lit la sortie de `ffprobe -print_format json -show_format -show_streams`.
    /// Les dimensions sont celles de la première piste vidéo, **telles qu'on les voit à l'écran** :
    /// une vidéo de téléphone filmée en portrait est stockée en 1920×1080 avec une rotation de
    /// ±90°, et devient donc 1080×1920 ici.
    pub fn from_ffprobe_json(json: &str) -> Result<ProbeReport, ProbeError> {
        let raw: RawProbe = serde_json::from_str(json).map_err(|_| ProbeError::InvalidJson)?;

        let format = raw.format;
        let format_name = format
            .as_ref()
            .and_then(|format| format.format_name.clone())
            .unwrap_or_default();
        let seconds: f64 = format
            .and_then(|format| format.duration)
            .and_then(|duration| duration.trim().parse().ok())
            .filter(|seconds: &f64| seconds.is_finite() && *seconds >= 0.0)
            .ok_or(ProbeError::MissingDuration)?;
        let duration_ms = (seconds * 1000.0).round() as u64;

        let mut video_codecs = Vec::new();
        let mut audio_codecs = Vec::new();
        let mut dimensions = None;

        for stream in raw.streams {
            let quarter_turn = stream.is_quarter_turn();
            let codec = stream.codec_name.unwrap_or_else(|| "unknown".to_string());
            match stream.codec_type.as_deref() {
                Some("video") => {
                    if dimensions.is_none() {
                        dimensions = Some(if quarter_turn {
                            (stream.height, stream.width)
                        } else {
                            (stream.width, stream.height)
                        });
                    }
                    video_codecs.push(codec);
                }
                Some("audio") => audio_codecs.push(codec),
                _ => {}
            }
        }

        let (width, height) = dimensions.ok_or(ProbeError::NoVideoStream)?;
        let (Some(width), Some(height)) = (width, height) else {
            return Err(ProbeError::MissingDimensions);
        };
        if width == 0 || height == 0 {
            return Err(ProbeError::MissingDimensions);
        }

        Ok(ProbeReport {
            format_name,
            duration_ms,
            width,
            height,
            video_codecs,
            audio_codecs,
        })
    }
}
