//! The settings under More that F48 added survive a trip through `lumen.toml`, and old files without them load
//! with the defaults.

use lumen_app::config::{AppConfig, Settings};
use lumen_app::frame_rate::FrameRateChoice;
use lumen_app::more_settings::{GrabChoice, PrefixChoice, ScalingChoice, TouchChoice, with_prefix};
use lumen_input::{Action, Bindings, Key, Modifier};
use lumen_render::ScalingMode;

fn round_trip(settings: Settings) -> Settings {
    let config = AppConfig {
        settings,
        ..AppConfig::default()
    };
    let text = config.to_toml();
    AppConfig::from_toml(&text)
        .unwrap_or_else(|e| panic!("{e}\n{text}"))
        .settings
}

#[test]
fn scaling_mode_round_trips() {
    for choice in ScalingChoice::ALL {
        let s = Settings {
            scaling: choice,
            ..Settings::default()
        };
        assert_eq!(round_trip(s).scaling, choice);
    }
    assert_eq!(ScalingChoice::Smooth.mode(), ScalingMode::Linear);
    assert_eq!(ScalingChoice::Sharp.mode(), ScalingMode::Nearest);
    assert_eq!(ScalingChoice::Whole.mode(), ScalingMode::Integer);
}

#[test]
fn virtual_display_per_host_round_trips() {
    let mut s = Settings {
        virtual_display: true,
        ..Settings::default()
    };
    s.set_virtual_display_for("HOST-A", Some(false));
    s.set_virtual_display_for("HOST-B", Some(true));
    let back = round_trip(s);
    assert!(!back.virtual_display_for("HOST-A"));
    assert!(back.virtual_display_for("HOST-B"));
    // A Host with no choice of its own follows the default switch.
    assert!(back.virtual_display_for("HOST-C"));

    let mut off = back.clone();
    off.virtual_display = false;
    assert!(!off.virtual_display_for("HOST-C"));
    assert!(off.virtual_display_for("HOST-B"));
    off.set_virtual_display_for("HOST-B", None);
    assert!(!off.virtual_display_for("HOST-B"));
    assert!(!round_trip(off).virtual_display_hosts.contains_key("HOST-B"));
}

#[test]
fn input_grab_round_trips() {
    for choice in GrabChoice::ALL {
        let s = Settings {
            input_grab: choice,
            ..Settings::default()
        };
        assert_eq!(round_trip(s).input_grab, choice);
    }
    assert_eq!(GrabChoice::Off.wanted(true), None);
    assert_eq!(GrabChoice::Fullscreen.wanted(true), Some(true));
    assert_eq!(GrabChoice::Fullscreen.wanted(false), Some(false));
    assert_eq!(GrabChoice::Always.wanted(false), Some(true));
}

#[test]
fn touch_mode_round_trips() {
    for choice in TouchChoice::ALL {
        let s = Settings {
            touch: choice,
            ..Settings::default()
        };
        assert_eq!(round_trip(s).touch, choice);
    }
    assert!(TouchChoice::Trackpad.built());
}

#[test]
fn combo_prefix_round_trips_and_replaces_the_input_file_prefix() {
    for choice in PrefixChoice::ALL.map(Some).into_iter().chain([None]) {
        let s = Settings {
            combo_prefix: choice,
            ..Settings::default()
        };
        assert_eq!(round_trip(s).combo_prefix, choice);
    }

    let base = Bindings::default();
    assert_eq!(with_prefix(&base, None), base);
    let ctrl_alt = with_prefix(&base, Some(PrefixChoice::CtrlAlt));
    assert_eq!(
        ctrl_alt.prefix().iter().copied().collect::<Vec<_>>(),
        vec![Modifier::Ctrl, Modifier::Alt]
    );
    // The keys stay as input.toml bound them.
    for action in Action::ALL {
        assert_eq!(ctrl_alt.key_for(action), base.key_for(action));
    }
    assert_eq!(ctrl_alt.action_for(Key::Z), Some(Action::ToggleGrab));
    assert_eq!(PrefixChoice::CtrlAltShift.label(), "Ctrl+Alt+Shift");
}

#[test]
fn an_older_lumen_toml_loads_with_the_defaults() {
    let config = AppConfig::from_toml("[settings]\nfps = 30\nvirtual_display = false\n").unwrap();
    let s = config.settings;
    assert_eq!(s.fps, FrameRateChoice::Fixed(30));
    assert_eq!(s.scaling, ScalingChoice::Smooth);
    assert!(s.virtual_display_hosts.is_empty());
    assert!(!s.virtual_display_for("ANY"));
    assert_eq!(s.input_grab, GrabChoice::Off);
    assert_eq!(s.touch, TouchChoice::Trackpad);
    assert_eq!(s.combo_prefix, None);
}

#[test]
fn every_new_setting_together_round_trips() {
    let mut s = Settings {
        scaling: ScalingChoice::Whole,
        input_grab: GrabChoice::Fullscreen,
        touch: TouchChoice::Direct,
        combo_prefix: Some(PrefixChoice::CtrlSuper),
        ..Settings::default()
    };
    s.set_virtual_display_for("0123-ABCD", Some(false));
    assert_eq!(round_trip(s.clone()), s);
}
