//! The Frame rate setting: the rate asked of the Host for a screen's refresh rate, and how it is saved.

use lumen_app::config::{AppConfig, Settings};
use lumen_app::frame_rate::FrameRateChoice;

#[test]
fn match_screen_asks_for_the_screens_rate() {
    // Thousandths of a hertz, as winit gives them, and the whole rate asked for.
    let screens = [
        (60_000, 60),
        (59_940, 60),
        (59_951, 60),
        (75_025, 75),
        (119_880, 120),
        (120_000, 120),
        (143_856, 144),
        (144_000, 144),
        (164_998, 165),
        (239_760, 240),
    ];
    for (millihertz, fps) in screens {
        assert_eq!(
            FrameRateChoice::MatchScreen.fps(Some(millihertz)),
            fps,
            "a screen at {millihertz} mHz"
        );
    }
}

#[test]
fn a_screen_that_does_not_say_its_rate_gets_60() {
    // Android and some X servers give none, or zero.
    assert_eq!(FrameRateChoice::MatchScreen.fps(None), 60);
    assert_eq!(FrameRateChoice::MatchScreen.fps(Some(0)), 60);
}

#[test]
fn a_fixed_rate_ignores_the_screen() {
    for fps in [30, 60, 120] {
        for screen in [None, Some(60_000), Some(144_000)] {
            assert_eq!(FrameRateChoice::Fixed(fps).fps(screen), fps);
        }
    }
}

#[test]
fn the_default_is_still_60() {
    assert_eq!(Settings::default().fps, FrameRateChoice::Fixed(60));
    assert_eq!(
        AppConfig::from_toml("").unwrap().settings.fps,
        FrameRateChoice::Fixed(60)
    );
}

#[test]
fn both_kinds_are_saved_and_read_back() {
    // A number is what every older lumen.toml holds.
    let old = AppConfig::from_toml("[settings]\nfps = 120\n").unwrap();
    assert_eq!(old.settings.fps, FrameRateChoice::Fixed(120));
    assert!(old.to_toml().contains("fps = 120"));

    let mut config = AppConfig::default();
    config.settings.fps = FrameRateChoice::MatchScreen;
    let text = config.to_toml();
    assert!(text.contains("fps = \"match-screen\""), "{text}");
    assert_eq!(AppConfig::from_toml(&text).unwrap(), config);

    assert!(AppConfig::from_toml("[settings]\nfps = \"fast\"\n").is_err());
}

#[test]
fn the_settings_offer_the_fixed_rates_and_the_screens() {
    for fps in [30, 60, 120] {
        assert!(FrameRateChoice::SHOWN.contains(&FrameRateChoice::Fixed(fps)));
    }
    assert_eq!(
        FrameRateChoice::SHOWN.contains(&FrameRateChoice::MatchScreen),
        !cfg!(target_os = "android")
    );
}
