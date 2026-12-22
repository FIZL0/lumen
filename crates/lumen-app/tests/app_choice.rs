//! The app a Host streams: the person's choice from Host details while the Host still lists it, else Desktop.

use lumen_app::app_choice::{self, DEFAULT_LABEL};
use lumen_app::config::{AppConfig, Settings};
use lumen_proto::http::{APOLLO_PERMISSION_DENIED_APP_ID, App};

fn app(id: u32, title: &str) -> App {
    App {
        id,
        title: title.to_string(),
        hdr_supported: false,
        uuid: None,
        idx: None,
    }
}

fn two_apps() -> Vec<App> {
    vec![app(1, "Desktop"), app(2, "Steam Big Picture")]
}

#[test]
fn the_saved_app_is_streamed_while_the_host_lists_it() {
    let apps = two_apps();
    let picked = app_choice::pick_app(&apps, Some("Steam Big Picture")).unwrap();
    assert_eq!(picked.id, 2);
    // A title saved in another case still finds its app.
    let picked = app_choice::pick_app(&apps, Some("steam big picture")).unwrap();
    assert_eq!(picked.id, 2);
}

#[test]
fn a_missing_app_falls_back_to_desktop() {
    let apps = vec![app(7, "Notepad"), app(1, "Desktop")];
    let picked = app_choice::pick_app(&apps, Some("Gone app")).unwrap();
    assert_eq!(picked.title, "Desktop");
}

#[test]
fn no_choice_streams_desktop_else_the_first_app() {
    let apps = vec![app(7, "Notepad"), app(1, "Desktop")];
    assert_eq!(app_choice::pick_app(&apps, None).unwrap().id, 1);
    let no_desktop = vec![app(7, "Notepad"), app(8, "Paint")];
    assert_eq!(app_choice::pick_app(&no_desktop, None).unwrap().id, 7);
    assert_eq!(app_choice::pick_app(&no_desktop, Some("Gone")).unwrap().id, 7);
    assert!(app_choice::pick_app(&[], Some("Notepad")).is_none());
}

#[test]
fn apollos_placeholder_is_never_offered_or_picked() {
    let apps = vec![
        app(APOLLO_PERMISSION_DENIED_APP_ID, "Permission denied"),
        app(1, "Desktop"),
    ];
    assert_eq!(app_choice::choices(&apps), vec!["Desktop".to_string()]);
    let picked = app_choice::pick_app(&apps, Some("Permission denied")).unwrap();
    assert_eq!(picked.id, 1);
}

#[test]
fn the_choice_is_saved_per_host_and_survives_lumen_toml() {
    let mut settings = Settings::default();
    assert!(app_choice::saved_app(&settings, "HOST-A").is_none());
    assert!(app_choice::set_app(&mut settings, "HOST-A", Some("Steam Big Picture".into())));
    assert!(!app_choice::set_app(&mut settings, "HOST-A", Some("Steam Big Picture".into())));
    assert!(app_choice::saved_app(&settings, "HOST-B").is_none());

    let config = AppConfig {
        settings,
        ..AppConfig::default()
    };
    let back = AppConfig::from_toml(&config.to_toml()).unwrap();
    assert_eq!(
        app_choice::saved_app(&back.settings, "HOST-A"),
        Some("Steam Big Picture")
    );

    // Desktop (default) forgets the choice.
    let mut settings = back.settings;
    assert!(app_choice::set_app(&mut settings, "HOST-A", None));
    assert!(settings.app_hosts.is_empty());
}

#[test]
fn an_old_lumen_toml_has_no_choices() {
    let config = AppConfig::from_toml("client_id = \"x\"\n[settings]\naudio = true\n").unwrap();
    assert!(config.settings.app_hosts.is_empty());
}

#[test]
fn the_app_row_says_what_streams() {
    let known = vec!["Desktop".to_string(), "Steam Big Picture".to_string()];
    assert_eq!(app_choice::label(None, Some(&known)), DEFAULT_LABEL);
    assert_eq!(
        app_choice::label(Some("Steam Big Picture"), Some(&known)),
        "Steam Big Picture"
    );
    // Before the Host answered, the saved title shows as it is.
    assert_eq!(app_choice::label(Some("Paint"), None), "Paint");
    // Gone from the Host's list: it says Desktop streams instead.
    assert_eq!(
        app_choice::label(Some("Paint"), Some(&known)),
        "Paint (gone: Desktop)"
    );
}
