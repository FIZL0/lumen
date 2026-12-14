//! The Portrait setting's three choices (Follow device, Off, Always): saved in `lumen.toml` and read back, the
//! older bool form, and the orientation each one asks for.

use lumen_app::config::{AppConfig, ConfigStore};
use lumen_app::portrait::{Orientation, PortraitChoice};

#[test]
fn each_portrait_choice_round_trips_through_lumen_toml() {
    for choice in PortraitChoice::ALL {
        let mut config = AppConfig::default();
        config.settings.portrait = choice;
        let text = config.to_toml();
        assert!(
            text.contains(&format!("portrait = \"{}\"", choice.as_str())),
            "{choice:?} saved as:\n{text}"
        );
        let back = AppConfig::from_toml(&text).unwrap();
        assert_eq!(back.settings.portrait, choice);
        assert_eq!(back, config);
    }
}

#[test]
fn each_portrait_choice_round_trips_through_the_config_dir() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::at(dir.path());
    for choice in PortraitChoice::ALL {
        let mut config = store.load().unwrap();
        config.settings.portrait = choice;
        store.save(&config).unwrap();
        assert_eq!(store.load().unwrap().settings.portrait, choice);
    }
}

#[test]
fn the_names_in_lumen_toml() {
    for (text, choice) in [
        ("follow-device", PortraitChoice::FollowDevice),
        ("off", PortraitChoice::Off),
        ("always", PortraitChoice::Always),
    ] {
        let config = AppConfig::from_toml(&format!("[settings]\nportrait = \"{text}\"\n")).unwrap();
        assert_eq!(config.settings.portrait, choice);
    }
    assert!(AppConfig::from_toml("[settings]\nportrait = \"sideways\"\n").is_err());
}

#[test]
fn an_older_bool_portrait_still_reads() {
    let on = AppConfig::from_toml("[settings]\nportrait = true\n").unwrap();
    assert_eq!(on.settings.portrait, PortraitChoice::Always);
    // Off was the computer's way; phones followed the device whatever the bool said.
    let off = AppConfig::from_toml("[settings]\nportrait = false\n").unwrap();
    assert_eq!(off.settings.portrait, PortraitChoice::default());
}

#[test]
fn a_missing_portrait_takes_the_platform_default() {
    let config = AppConfig::from_toml("[settings]\nfps = 30\n").unwrap();
    assert_eq!(config.settings.portrait, PortraitChoice::default());
    let expected = if lumen_app::portrait::follows_device() {
        PortraitChoice::FollowDevice
    } else {
        PortraitChoice::Off
    };
    assert_eq!(PortraitChoice::default(), expected);
}

#[test]
fn the_orientation_each_choice_asks_for() {
    let wide = (1920, 1080);
    let tall = (1080, 1920);
    use PortraitChoice::*;
    assert_eq!(FollowDevice.orientation(wide), Some(Orientation::Landscape));
    assert_eq!(FollowDevice.orientation(tall), Some(Orientation::Portrait));
    assert_eq!(FollowDevice.orientation((0, 0)), None);
    assert_eq!(Off.orientation(wide), None);
    assert_eq!(Off.orientation(tall), None);
    assert_eq!(Always.orientation(wide), Some(Orientation::Portrait));
    assert_eq!(Always.orientation(tall), Some(Orientation::Portrait));
}

#[test]
fn the_key_combo_turns_portrait_on_and_off() {
    let wide = (1920, 1080);
    let tall = (1080, 1920);
    use PortraitChoice::*;
    assert_eq!(Off.toggled(wide), Always);
    assert_eq!(Always.toggled(wide), Off);
    // Following the device: a tall window is portrait now, so the combo turns it off; a wide one turns it on.
    assert_eq!(FollowDevice.toggled(tall), Off);
    assert_eq!(FollowDevice.toggled(wide), Always);
}
