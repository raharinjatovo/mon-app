use app::media::probe::{ProbeError, ProbeReport};
use app::media::rules::{MAX_DURATION_MS, Rejection, check, poster_time_ms};

const H264_PORTRAIT: &str = include_str!("fixtures/ffprobe/h264_portrait.json");
const HEVC: &str = include_str!("fixtures/ffprobe/hevc.json");
const TWO_VIDEO_STREAMS: &str = include_str!("fixtures/ffprobe/two_video_streams.json");
const TOO_LONG: &str = include_str!("fixtures/ffprobe/too_long.json");
const NO_AUDIO: &str = include_str!("fixtures/ffprobe/no_audio.json");
const OPUS_AUDIO: &str = include_str!("fixtures/ffprobe/opus_audio.json");
const NO_DIMENSIONS: &str = include_str!("fixtures/ffprobe/no_dimensions.json");
const NO_DURATION: &str = include_str!("fixtures/ffprobe/no_duration.json");
const AUDIO_ONLY: &str = include_str!("fixtures/ffprobe/audio_only.json");
const GARBAGE: &str = include_str!("fixtures/ffprobe/garbage.txt");
const HLS_PLAYLIST: &str = include_str!("fixtures/ffprobe/hls_playlist.json");
const ROTATED_SIDE_DATA_MINUS_90: &str = include_str!("fixtures/ffprobe/rotated_side_data_minus90.json");
const ROTATED_SIDE_DATA_90: &str = include_str!("fixtures/ffprobe/rotated_side_data_90.json");
const ROTATED_TAGS_90: &str = include_str!("fixtures/ffprobe/rotated_tags_90.json");
const ROTATED_TAGS_270: &str = include_str!("fixtures/ffprobe/rotated_tags_270.json");
const ROTATED_180: &str = include_str!("fixtures/ffprobe/rotated_180.json");
const ROTATED_0: &str = include_str!("fixtures/ffprobe/rotated_0.json");
const ROTATED_TOO_LARGE: &str = include_str!("fixtures/ffprobe/rotated_too_large.json");

const IPHONE_MESSAGE: &str = "Ce format vidéo (HEVC) n'est pas encore pris en charge. Sur iPhone : Réglages › Appareil photo › Formats › « Le plus compatible », puis filme à nouveau.";

fn parse(json: &str) -> ProbeReport {
    ProbeReport::from_ffprobe_json(json).expect("la fixture doit être lisible")
}

#[test]
fn parses_h264_portrait() {
    let report = parse(H264_PORTRAIT);
    assert_eq!(report.width, 1080);
    assert_eq!(report.height, 1920);
    assert_eq!(report.duration_ms, 12_500);
    assert_eq!(report.video_codecs, vec!["h264"]);
    assert_eq!(report.audio_codecs, vec!["aac"]);
}

#[test]
fn rejects_invalid_json() {
    assert_eq!(ProbeReport::from_ffprobe_json(GARBAGE), Err(ProbeError::InvalidJson));
}

#[test]
fn accepts_h264_aac() {
    assert_eq!(check(&parse(H264_PORTRAIT)), Ok(()));
}

#[test]
fn accepts_h264_without_audio() {
    let report = parse(NO_AUDIO);
    assert!(report.audio_codecs.is_empty());
    assert_eq!(check(&report), Ok(()));
}

#[test]
fn rejects_hevc_with_iphone_message() {
    let rejection = check(&parse(HEVC)).unwrap_err();
    assert_eq!(rejection, Rejection::UnsupportedVideoCodec("hevc".into()));
    assert_eq!(rejection.user_message(), IPHONE_MESSAGE);
}

#[test]
fn rejects_opus_audio() {
    assert_eq!(
        check(&parse(OPUS_AUDIO)),
        Err(Rejection::UnsupportedAudioCodec("opus".into()))
    );
}

#[test]
fn rejects_two_video_streams() {
    assert_eq!(check(&parse(TWO_VIDEO_STREAMS)), Err(Rejection::TooManyStreams));
}

#[test]
fn rejects_91_seconds() {
    assert_eq!(check(&parse(TOO_LONG)), Err(Rejection::TooLong { duration_ms: 91_000 }));
}

#[test]
fn accepts_exactly_90_seconds() {
    let mut report = parse(H264_PORTRAIT);
    report.duration_ms = MAX_DURATION_MS;
    assert_eq!(check(&report), Ok(()));
}

#[test]
fn rejects_side_over_1920() {
    let mut report = parse(H264_PORTRAIT);
    report.width = 2160;
    report.height = 3840;
    assert_eq!(
        check(&report),
        Err(Rejection::TooLarge {
            width: 2160,
            height: 3840
        })
    );
}

#[test]
fn poster_time_is_one_second_or_half() {
    assert_eq!(poster_time_ms(12_500), 1000);
    assert_eq!(poster_time_ms(800), 400);
    assert_eq!(poster_time_ms(0), 0);
}

#[test]
fn rejects_missing_dimensions() {
    assert_eq!(
        ProbeReport::from_ffprobe_json(NO_DIMENSIONS),
        Err(ProbeError::MissingDimensions)
    );
}

#[test]
fn rejects_missing_duration() {
    assert_eq!(
        ProbeReport::from_ffprobe_json(NO_DURATION),
        Err(ProbeError::MissingDuration)
    );
}

#[test]
fn rejects_audio_only_file() {
    assert_eq!(
        ProbeReport::from_ffprobe_json(AUDIO_ONLY),
        Err(ProbeError::NoVideoStream)
    );
}

#[test]
fn reads_the_container_format_name() {
    assert_eq!(parse(H264_PORTRAIT).format_name, "mov,mp4,m4a,3gp,3g2,mj2");
}

#[test]
fn rejects_a_container_that_is_not_mp4_or_mov() {
    let report = parse(HLS_PLAYLIST);
    assert_eq!(report.format_name, "hls");
    let rejection = check(&report).unwrap_err();
    assert_eq!(rejection, Rejection::UnsupportedContainer("hls".into()));
    assert_eq!(
        rejection.user_message(),
        "Ce fichier n'est pas un MP4 ou un MOV : seuls ces conteneurs sont pris en charge."
    );
}

#[test]
fn rejects_an_empty_container_name() {
    let mut report = parse(H264_PORTRAIT);
    report.format_name = String::new();
    assert_eq!(check(&report), Err(Rejection::UnsupportedContainer(String::new())));
}

#[test]
fn a_minus_90_display_matrix_swaps_width_and_height() {
    let report = parse(ROTATED_SIDE_DATA_MINUS_90);
    assert_eq!((report.width, report.height), (1080, 1920));
}

#[test]
fn a_plus_90_display_matrix_swaps_width_and_height() {
    let report = parse(ROTATED_SIDE_DATA_90);
    assert_eq!((report.width, report.height), (1080, 1920));
}

#[test]
fn the_rotate_tag_swaps_width_and_height() {
    assert_eq!(
        (parse(ROTATED_TAGS_90).width, parse(ROTATED_TAGS_90).height),
        (1080, 1920)
    );
    assert_eq!(
        (parse(ROTATED_TAGS_270).width, parse(ROTATED_TAGS_270).height),
        (1080, 1920)
    );
}

#[test]
fn a_180_or_zero_rotation_keeps_the_dimensions() {
    for json in [ROTATED_180, ROTATED_0] {
        let report = parse(json);
        assert_eq!((report.width, report.height), (1920, 1080));
    }
}

#[test]
fn a_rotated_video_is_still_checked_against_the_side_limit() {
    let report = parse(ROTATED_TOO_LARGE);
    assert_eq!((report.width, report.height), (2160, 3840));
    assert_eq!(
        check(&report),
        Err(Rejection::TooLarge {
            width: 2160,
            height: 3840
        })
    );
}
