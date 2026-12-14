//! Wake on the Host list: an offline saved Host whose MAC was saved offers Wake; one without a MAC, or one
//! online, does not.

use lumen_app::config::{AppConfig, SavedHost};
use lumen_app::hosts::merge_hosts;

const MAC: &str = "16:00:18:77:44:06";

fn host(id: &str, mac: Option<&str>) -> SavedHost {
    SavedHost {
        name: id.to_lowercase(),
        unique_id: id.into(),
        addresses: vec![format!("192.168.1.{}:47989", id.len())],
        paired: true,
        mac: mac.map(str::to_string),
    }
}

#[test]
fn offline_row_with_a_saved_mac_offers_wake() {
    let mut config = AppConfig::default();
    config.upsert_host(host("DESK", Some(MAC)));
    let rows = merge_hosts(&config, &[]);
    let row = &rows[0];
    assert!(!row.online);
    assert_eq!(row.mac.map(|m| m.to_string()).as_deref(), Some(MAC));
    assert!(row.offers_wake());
}

#[test]
fn offline_row_without_a_mac_offers_no_wake() {
    let mut config = AppConfig::default();
    config.upsert_host(host("LAPTOP", None));
    let rows = merge_hosts(&config, &[]);
    assert!(!rows[0].online);
    assert!(!rows[0].offers_wake());
}

#[tokio::test]
async fn waking_a_row_without_a_mac_sends_nothing() {
    let mut config = AppConfig::default();
    config.upsert_host(host("LAPTOP", None));
    let rows = merge_hosts(&config, &[]);
    let err = lumen_app::hosts::wake_host(&rows[0]).await.unwrap_err();
    assert!(err.contains("no saved MAC"), "{err}");
}

#[test]
fn online_row_offers_no_wake() {
    let mut config = AppConfig::default();
    config.upsert_host(host("DESK", Some(MAC)));
    let mut rows = merge_hosts(&config, &[]);
    rows[0].online = true;
    assert!(!rows[0].offers_wake());
}

#[test]
fn a_bad_saved_mac_offers_no_wake() {
    let mut config = AppConfig::default();
    config.upsert_host(host("DESK", Some("00:00:00:00:00:00")));
    assert!(!merge_hosts(&config, &[])[0].offers_wake());
}

#[test]
fn connect_saves_the_mac_from_https_serverinfo() {
    let mut config = AppConfig::default();
    config.upsert_host(host("DESK", None));
    // Plain HTTP hides the MAC as all zeroes: nothing is saved.
    assert!(!config.remember_mac("DESK", Some("00:00:00:00:00:00")));
    assert!(!config.remember_mac("DESK", None));
    assert_eq!(config.hosts[0].mac, None);
    // Over HTTPS the Host gives it; any spelling is saved as colon-separated lower case.
    assert!(config.remember_mac("DESK", Some("16-00-18-77-44-06")));
    assert_eq!(config.hosts[0].mac.as_deref(), Some(MAC));
    // The same MAC again changes nothing; an unknown Host is not added.
    assert!(!config.remember_mac("DESK", Some(MAC)));
    assert!(!config.remember_mac("OTHER", Some(MAC)));
    assert_eq!(config.hosts.len(), 1);
}

#[test]
fn the_saved_mac_survives_the_config_file_and_a_later_upsert() {
    let mut config = AppConfig::default();
    config.upsert_host(host("DESK", Some(MAC)));
    // Discovery merges the Host again with no MAC: the saved one stays.
    config.upsert_host(SavedHost {
        name: "desk".into(),
        unique_id: "DESK".into(),
        ..SavedHost::default()
    });
    let back = AppConfig::from_toml(&config.to_toml()).unwrap();
    assert_eq!(back.hosts[0].mac.as_deref(), Some(MAC));
    // A config written before Wake (no `mac`) still reads.
    let old = "[[hosts]]\nname = \"desk\"\nunique_id = \"DESK\"\naddresses = [\"10.0.0.5:47989\"]\npaired = true\n";
    assert_eq!(AppConfig::from_toml(old).unwrap().hosts[0].mac, None);
}
