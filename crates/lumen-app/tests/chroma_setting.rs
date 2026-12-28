//! The chroma half of the Codec · chroma setting: Auto asks for 4:4:4 when the Host's serverinfo lists it for
//! the codec (and this device's decoder takes it), 4:2:0 otherwise; the 4:2:0 choice never asks for 4:4:4.

use lumen_app::config::{AppConfig, ChromaChoice, CodecChoice, Settings};
use lumen_app::session::{
    DECODER_TAKES_444, FFMPEG_TAKES_444, MEDIACODEC_TAKES_444, SCM_AV1_HIGH8_444, SCM_AV1_MAIN8,
    SCM_H264_HIGH8_444, SCM_HEVC, SCM_HEVC_REXT8_444, VIDEOTOOLBOX_TAKES_444, choose_codec,
    choose_yuv444, decoder_acceleration,
};
use lumen_decode::Acceleration;
use lumen_proto::http::ServerInfo;
use lumen_proto::rtsp::VideoCodec;

#[test]
fn a_444_stream_and_a_420_one_both_take_the_best_decoder() {
    assert_eq!(decoder_acceleration(true), Acceleration::Auto);
    assert_eq!(decoder_acceleration(false), Acceleration::Auto);
}

/// A synthetic serverinfo reply with this `ServerCodecModeSupport`.
fn server_info(codec_mode_support: u32) -> ServerInfo {
    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<root status_code="200"><hostname>synthetic</hostname><appversion>7.1.431.-1</appversion><GfeVersion>3.23.0.74</GfeVersion><uniqueid>6F0F1C2A-0000-4000-8000-000000000002</uniqueid><HttpsPort>47984</HttpsPort><ExternalPort>47989</ExternalPort><MaxLumaPixelsHEVC>1869449984</MaxLumaPixelsHEVC><mac>02:00:00:00:00:02</mac><ServerCodecModeSupport>{codec_mode_support}</ServerCodecModeSupport><PairStatus>1</PairStatus><currentgame>0</currentgame><state>SUNSHINE_SERVER_FREE</state></root>"#
    );
    ServerInfo::parse(&xml).expect("synthetic serverinfo parses")
}

/// What a Stream asks for with these settings from a Host with this serverinfo: the codec and 4:4:4 or not.
fn asked(
    settings: &Settings,
    info: &ServerInfo,
    decoder_takes_444: &[VideoCodec],
) -> (VideoCodec, bool) {
    let codec = choose_codec(settings.codec, info.codec_mode_support);
    let yuv444 = choose_yuv444(
        settings.chroma,
        codec,
        info.codec_mode_support,
        decoder_takes_444,
    );
    (codec, yuv444)
}

const H264: u32 = 0x1;

#[test]
fn auto_asks_for_444_when_the_host_lists_it_for_the_codec() {
    let auto = Settings::default();
    assert_eq!(auto.chroma, ChromaChoice::Auto);

    // HEVC with HEVC 4:4:4: Auto picks HEVC, then 4:4:4.
    let info = server_info(H264 | SCM_HEVC | SCM_HEVC_REXT8_444);
    assert_eq!(
        asked(&auto, &info, FFMPEG_TAKES_444),
        (VideoCodec::Hevc, true)
    );

    // H.264 only, with H.264 4:4:4 (what the recorded Sunshine fixture reports: 262145).
    let info = server_info(262_145);
    assert_eq!(info.codec_mode_support, H264 | SCM_H264_HIGH8_444);
    assert_eq!(
        asked(&auto, &info, FFMPEG_TAKES_444),
        (VideoCodec::H264, true)
    );

    // AV1 picked by hand, with AV1 4:4:4.
    let av1 = Settings {
        codec: CodecChoice::Av1,
        ..Settings::default()
    };
    let info = server_info(H264 | SCM_AV1_MAIN8 | SCM_AV1_HIGH8_444);
    assert_eq!(
        asked(&av1, &info, FFMPEG_TAKES_444),
        (VideoCodec::Av1, true)
    );
}

#[test]
fn auto_falls_back_to_420() {
    let auto = Settings::default();

    // No 4:4:4 bit at all (the synthetic Apollo fixture's 3843).
    assert_eq!(
        asked(&auto, &server_info(3843), FFMPEG_TAKES_444),
        (VideoCodec::Hevc, false)
    );

    // 4:4:4 listed only for another codec: H.264 4:4:4, but Auto picks HEVC.
    let info = server_info(H264 | SCM_H264_HIGH8_444 | SCM_HEVC);
    assert_eq!(
        asked(&auto, &info, FFMPEG_TAKES_444),
        (VideoCodec::Hevc, false)
    );

    // The Host lists HEVC 4:4:4, but this device's decoder takes 4:2:0 only (MediaCodec).
    let info = server_info(H264 | SCM_HEVC | SCM_HEVC_REXT8_444);
    assert_eq!(
        asked(&auto, &info, MEDIACODEC_TAKES_444),
        (VideoCodec::Hevc, false)
    );

    // An older Host that sends no ServerCodecModeSupport.
    assert_eq!(
        asked(&auto, &server_info(0), FFMPEG_TAKES_444),
        (VideoCodec::H264, false)
    );
}

/// Each codec picked by hand, on a Host that lists 4:4:4 for all three.
fn asked_per_codec(decoder_takes_444: &[VideoCodec]) -> [(VideoCodec, bool); 3] {
    let info = server_info(
        H264 | SCM_HEVC
            | SCM_AV1_MAIN8
            | SCM_H264_HIGH8_444
            | SCM_HEVC_REXT8_444
            | SCM_AV1_HIGH8_444,
    );
    [CodecChoice::H264, CodecChoice::Hevc, CodecChoice::Av1].map(|codec| {
        let settings = Settings {
            codec,
            ..Settings::default()
        };
        asked(&settings, &info, decoder_takes_444)
    })
}

#[test]
fn videotoolbox_is_asked_for_444_in_hevc_only() {
    assert_eq!(
        asked_per_codec(VIDEOTOOLBOX_TAKES_444),
        [
            (VideoCodec::H264, false),
            (VideoCodec::Hevc, true),
            (VideoCodec::Av1, false),
        ]
    );
}

#[test]
fn ffmpeg_is_asked_for_444_in_every_codec_and_mediacodec_in_none() {
    assert!(asked_per_codec(FFMPEG_TAKES_444).iter().all(|a| a.1));
    assert!(!asked_per_codec(MEDIACODEC_TAKES_444).iter().any(|a| a.1));
}

#[test]
fn this_platform_uses_its_own_decoders_list() {
    let want = match std::env::consts::OS {
        "macos" | "ios" => VIDEOTOOLBOX_TAKES_444,
        "android" => MEDIACODEC_TAKES_444,
        _ => FFMPEG_TAKES_444,
    };
    assert_eq!(DECODER_TAKES_444, want);
}

#[test]
fn the_420_choice_never_asks_for_444() {
    let only_420 = Settings {
        chroma: ChromaChoice::Yuv420,
        ..Settings::default()
    };
    let everything = H264
        | SCM_HEVC
        | SCM_AV1_MAIN8
        | SCM_H264_HIGH8_444
        | SCM_HEVC_REXT8_444
        | SCM_AV1_HIGH8_444;
    let info = server_info(everything);
    for codec in [
        CodecChoice::Auto,
        CodecChoice::H264,
        CodecChoice::Hevc,
        CodecChoice::Av1,
    ] {
        let s = Settings {
            codec,
            ..only_420.clone()
        };
        assert!(!asked(&s, &info, FFMPEG_TAKES_444).1, "{codec:?}");
    }
}

#[test]
fn the_chroma_choice_is_saved() {
    for chroma in [ChromaChoice::Auto, ChromaChoice::Yuv420] {
        let config = AppConfig {
            settings: Settings {
                chroma,
                ..Settings::default()
            },
            ..AppConfig::default()
        };
        let text = config.to_toml();
        assert_eq!(AppConfig::from_toml(&text).unwrap().settings.chroma, chroma);
    }
    // A lumen.toml from before the setting asks for 4:4:4 when it can.
    let old = AppConfig::from_toml("[settings]\ncodec = \"hevc\"\n").unwrap();
    assert_eq!(old.settings.chroma, ChromaChoice::Auto);
    assert!(
        AppConfig::from_toml("[settings]\nchroma = \"yuv420\"\n")
            .unwrap()
            .settings
            .chroma
            == ChromaChoice::Yuv420
    );
}
