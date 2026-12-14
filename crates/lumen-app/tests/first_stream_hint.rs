//! The one-time hint at the first Stream that names the Key combo prefix: shown once, and remembered in
//! `lumen.toml` so it stays gone after a restart.

use lumen_app::config::{AppConfig, ConfigStore};

#[test]
fn hint_shows_only_once() {
    let mut config = AppConfig::default();
    assert!(!config.prefix_hint_shown);
    assert!(config.take_prefix_hint(), "the first Stream shows the hint");
    assert!(config.prefix_hint_shown);
    assert!(!config.take_prefix_hint(), "a second Stream does not");
    assert!(!config.take_prefix_hint());
}

#[test]
fn flag_is_saved_and_loaded() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::at(dir.path());

    let mut config = store.load().unwrap();
    assert!(config.take_prefix_hint());
    store.save(&config).unwrap();

    let text = std::fs::read_to_string(store.config_path()).unwrap();
    assert!(text.contains("prefix_hint_shown = true"), "{text}");

    // After a restart the hint does not show again.
    let mut again = store.load().unwrap();
    assert!(again.prefix_hint_shown);
    assert!(!again.take_prefix_hint());
}

#[test]
fn older_config_without_the_flag_shows_the_hint() {
    let config = AppConfig::from_toml("client_id = \"\"\n").unwrap();
    assert!(!config.prefix_hint_shown);
}
