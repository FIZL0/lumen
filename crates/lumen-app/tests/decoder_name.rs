//! B33: the stats overlay names the decoder that decodes the frames, not only the one opened at the Stream's
//! start (FFmpeg's VA-API decoder falls back to software on a 4:4:4 Stream the device cannot decode).

use lumen_app::stats::{StatsLevel, codec_text, overlay_lines, with_decoder};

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
