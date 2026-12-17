//! B33: the stats overlay names the decoder that decodes the frames, not only the one opened at the Stream's
//! start (FFmpeg's VA-API decoder falls back to software on a 4:4:4 Stream the device cannot decode).

use lumen_app::stats::{StatsLevel, codec_text, follow_decoder, overlay_lines, with_decoder};

#[test]
fn the_overlay_follows_a_fallback_to_software() {
    // As at the Stream's start: the status is the codec text, naming the decoder opened before any frame.
    let mut codec = codec_text(1920, 1080, "H.264", "ffmpeg-vaapi");
    let mut status = codec.clone();
    assert!(follow_decoder(&mut codec, &mut status, "ffmpeg-software"));
    assert_eq!(codec, "1920x1080 H.264 (ffmpeg-software)");
    assert_eq!(status, codec);
    // The same decoder again (it is sent once per change) changes nothing.
    assert!(!follow_decoder(&mut codec, &mut status, "ffmpeg-software"));
}

#[test]
fn a_status_saying_something_else_is_kept() {
    let mut codec = codec_text(1920, 1080, "H.264", "ffmpeg-vaapi");
    let mut status = "Ending the Stream…".to_string();
    assert!(follow_decoder(&mut codec, &mut status, "ffmpeg-software"));
    assert_eq!(codec, "1920x1080 H.264 (ffmpeg-software)");
    assert_eq!(status, "Ending the Stream…");
}

#[test]
fn before_the_stream_starts_nothing_is_named() {
    let mut codec = String::new();
    let mut status = "Connecting…".to_string();
    assert!(!follow_decoder(&mut codec, &mut status, "ffmpeg-software"));
    assert_eq!((codec.as_str(), status.as_str()), ("", "Connecting…"));
}

#[test]
fn codec_text_names_size_codec_and_decoder() {
    assert_eq!(
        codec_text(1920, 1080, "HEVC", "ffmpeg-vaapi"),
        "1920x1080 HEVC (ffmpeg-vaapi)"
    );
}

#[test]
fn a_fallback_to_software_renames_the_decoder() {
    let started = codec_text(1920, 1080, "HEVC", "ffmpeg-vaapi");
    let decoded = with_decoder(&started, "ffmpeg-software").expect("a new name");
    assert_eq!(decoded, "1920x1080 HEVC (ffmpeg-software)");

    // Both overlay steps show it (the status is the codec text once the Stream has started).
    let one = overlay_lines(StatsLevel::OneLine, None, &decoded, &decoded, 20_000, true);
    assert_eq!(one, vec!["1920x1080 HEVC (ffmpeg-software)".to_string()]);
    let full = overlay_lines(StatsLevel::Full, None, &decoded, &decoded, 20_000, true);
    assert!(full[0].contains("(ffmpeg-software)"), "{full:?}");
    assert!(!full.iter().any(|l| l.contains("vaapi")), "{full:?}");
}

#[test]
fn the_same_decoder_or_no_codec_yet_changes_nothing() {
    let started = codec_text(2560, 1440, "H.264", "ffmpeg-vaapi");
    assert_eq!(with_decoder(&started, "ffmpeg-vaapi"), None);
    assert_eq!(with_decoder("", "ffmpeg-software"), None);
    assert_eq!(with_decoder("Connecting…", "ffmpeg-software"), None);
}

#[test]
fn a_decoder_back_on_hardware_is_named_again() {
    let software = codec_text(1920, 1080, "AV1", "ffmpeg-software");
    assert_eq!(
        with_decoder(&software, "mediacodec").as_deref(),
        Some("1920x1080 AV1 (mediacodec)")
    );
}
