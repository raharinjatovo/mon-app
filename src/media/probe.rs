use serde::Deserialize;
use thiserror::Error;

/// Ce qu'on retient de la sortie JSON de `ffprobe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeReport {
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
}

#[derive(Deserialize)]
struct RawFormat {
    duration: Option<String>,
}

impl ProbeReport {
    /// Lit la sortie de `ffprobe -print_format json -show_format -show_streams`.
    /// Les dimensions sont celles de la première piste vidéo, telles que rapportées.
    pub fn from_ffprobe_json(json: &str) -> Result<ProbeReport, ProbeError> {
        let raw: RawProbe = serde_json::from_str(json).map_err(|_| ProbeError::InvalidJson)?;

        let seconds: f64 = raw
            .format
            .and_then(|format| format.duration)
            .and_then(|duration| duration.trim().parse().ok())
            .filter(|seconds: &f64| seconds.is_finite() && *seconds >= 0.0)
            .ok_or(ProbeError::MissingDuration)?;
        let duration_ms = (seconds * 1000.0).round() as u64;

        let mut video_codecs = Vec::new();
        let mut audio_codecs = Vec::new();
        let mut dimensions = None;

        for stream in raw.streams {
            let codec = stream.codec_name.unwrap_or_else(|| "unknown".to_string());
            match stream.codec_type.as_deref() {
                Some("video") => {
                    if dimensions.is_none() {
                        dimensions = Some((stream.width, stream.height));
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
            duration_ms,
            width,
            height,
            video_codecs,
            audio_codecs,
        })
    }
}
