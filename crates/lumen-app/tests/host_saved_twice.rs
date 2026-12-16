//! B27: a Host added by one typed address and paired by another is saved as two entries. When discovery answers
//! on both with one `uniqueid`, the saved entries merge into one paired Host, so the Host list shows it once and
//! Forget removes all of it.

use lumen_app::config::{AppConfig, SavedHost};
use lumen_app::hosts::merge_hosts;

fn saved_twice() -> AppConfig {
    let mut config = AppConfig::default();
    config.hosts.push(SavedHost {
        addresses: vec!["lumen-test-host:57989".into()],
        ..Default::default()
    });
    config.hosts.push(SavedHost {
        name: "lumen-test-host".into(),
        unique_id: "ID-TEST".into(),
        addresses: vec!["192.168.1.20:57989".into()],
        paired: true,
        mac: Some("16:00:18:77:44:06".into()),
    });
    config
}

fn seen() -> Vec<String> {
    vec![
        "lumen-test-host:57989".to_string(),
        "192.168.1.20:57989".to_string(),
    ]
}

#[test]
fn discovery_merges_the_two_saved_entries() {
    let mut config = saved_twice();
    assert!(config.learn_host("ID-TEST", "lumen-test-host", &seen()));
    assert_eq!(config.hosts.len(), 1, "{:?}", config.hosts);
    let host = &config.hosts[0];
    assert_eq!(host.unique_id, "ID-TEST");
    assert_eq!(host.name, "lumen-test-host");
    assert!(host.paired);
    assert_eq!(host.mac.as_deref(), Some("16:00:18:77:44:06"));
    assert_eq!(host.addresses, seen());
    // Nothing more to learn the second time.
    assert!(!config.learn_host("ID-TEST", "lumen-test-host", &seen()));
}

#[test]
fn forget_after_the_merge_leaves_nothing() {
    let mut config = saved_twice();
    config.learn_host("ID-TEST", "lumen-test-host", &seen());
    assert!(config.remove_host("ID-TEST"));
    assert!(config.hosts.is_empty());
    assert!(merge_hosts(&config, &[]).is_empty());
}

#[test]
fn other_hosts_are_left_alone() {
    let mut config = saved_twice();
    config.hosts.push(SavedHost {
        name: "other".into(),
        unique_id: "OTHER".into(),
        addresses: vec!["10.0.0.9:47989".into()],
        paired: true,
        mac: None,
    });
    config.hosts.push(SavedHost {
        addresses: vec!["10.0.0.10:47989".into()],
        ..Default::default()
    });
    config.learn_host("ID-TEST", "lumen-test-host", &seen());
    assert_eq!(config.hosts.len(), 3);
    assert_eq!(config.hosts[1].unique_id, "OTHER");
    assert!(config.hosts[2].unique_id.is_empty());
    assert!(!config.learn_host("", "nameless", &["10.0.0.10:47989".to_string()]));
}

#[test]
fn rows_before_discovery_merges_show_one_paired_row() {
    // The saved entries are still two (no discovery yet since the merge), but one already knows the
    // `uniqueid`: one row, paired.
    let mut config = saved_twice();
    config.hosts[0].unique_id = "ID-TEST".into();
    let rows = merge_hosts(&config, &[]);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].paired);
    assert_eq!(rows[0].name, "lumen-test-host");
    assert_eq!(rows[0].addresses, seen());
}
