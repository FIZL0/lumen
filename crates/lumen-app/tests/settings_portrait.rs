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
    // Phones followed the device whatever the bool said, and a computer's wide window stays wide.
    let off = AppConfig::from_toml("[settings]\nportrait = false\n").unwrap();
    assert_eq!(off.settings.portrait, PortraitChoice::FollowDevice);
}

#[test]
fn a_missing_portrait_follows_the_device() {
    let config = AppConfig::from_toml("[settings]\nfps = 30\n").unwrap();
    assert_eq!(config.settings.portrait, PortraitChoice::FollowDevice);
    assert_eq!(PortraitChoice::default(), PortraitChoice::FollowDevice);
}

#[test]
fn the_orientation_each_choice_asks_for() {
    let wide = (1920, 1080);
    let tall = (1080, 1920);
    use PortraitChoice::*;
    assert_eq!(FollowDevice.orientation(wide), Some(Orientation::Landscape));
    assert_eq!(FollowDevice.orientation(tall), Some(Orientation::Portrait));
    assert_eq!(FollowDevice.orientation((0, 0)), None);
    assert_eq!(Off.orientation(wide), Some(Orientation::Landscape));
    assert_eq!(Off.orientation(tall), Some(Orientation::Landscape));
    assert_eq!(Always.orientation(wide), Some(Orientation::Portrait));
    assert_eq!(Always.orientation(tall), Some(Orientation::Portrait));
}

#[test]
fn the_key_combo_turns_portrait_on_and_off() {
    let wide = (1920, 1080);
    let tall = (1080, 1920);
    use PortraitChoice::*;
    use lumen_app::portrait::Strategy::{self, HostDisplay};
    // A computer, so the window's shape is what Follow device shows.
    let t = |now: PortraitChoice, setting, window| now.toggled(setting, window, false, HostDisplay);
    // At the setting, the combo goes to its opposite.
    assert_eq!(t(Off, Off, wide), Always);
    assert_eq!(t(Always, Always, wide), Off);
    assert_eq!(t(FollowDevice, FollowDevice, tall), Off);
    assert_eq!(t(FollowDevice, FollowDevice, wide), Always);
    // Away from it, the combo goes back to the setting, so following the device is never lost for a Stream.
    assert_eq!(t(Off, FollowDevice, tall), FollowDevice);
    assert_eq!(t(Always, FollowDevice, wide), FollowDevice);
    assert_eq!(t(Always, Off, tall), Off);
    // A phone held upright with a Host that makes a tall display shows portrait, so the combo goes to Off.
    assert_eq!(
        FollowDevice.toggled(FollowDevice, tall, true, HostDisplay),
        Off
    );
    // B30: with a Host that cannot (Sunshine), Follow device keeps the wide desktop upright, so Off would
    // look the same: the combo goes to Always (the picture turned a quarter).
    assert_eq!(
        FollowDevice.toggled(FollowDevice, tall, true, Strategy::RotateLocally),
        Always
    );
}

#[test]
fn off_keeps_a_fixed_tall_size_wide() {
    use lumen_app::portrait::{Strategy, plan};
    // A tall fixed size with Off: the Host still gets a wide Stream.
    let p = plan(
        (1080, 1920),
        PortraitChoice::Off.orientation((1920, 1080)),
        Strategy::HostDisplay,
    );
    assert_eq!(p.size, (1920, 1080));
}
