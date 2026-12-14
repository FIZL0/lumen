//! What the Host list becomes once Pairing succeeds.

use lumen_proto::discover::DiscoveredHost;

use crate::config::{AppConfig, SavedHost};
use crate::hosts::{self, HostRow};

/// Saves the newly paired Host and returns the Host list to show. The Host just answered every
/// Pairing step, so its row is online even when the last discovery did not look at its address
/// (a typed address that was never added).
pub(super) fn rows_after_pairing(
    config: &mut AppConfig,
    discovered: &[DiscoveredHost],
    host: SavedHost,
) -> Vec<HostRow> {
    let unique_id = host.unique_id.clone();
    config.upsert_host(host);
    let mut rows = hosts::merge_hosts(config, discovered);
    for row in rows.iter_mut().filter(|r| r.unique_id == unique_id) {
        row.online = true;
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paired_host() -> SavedHost {
        SavedHost {
            name: "lumen-test-host".into(),
            unique_id: "ABCDEF".into(),
            addresses: vec!["192.168.1.20:47989".into()],
            paired: true,
            mac: None,
        }
    }

    /// Paired by a typed address that discovery never looked at: the Host just answered every
    /// Pairing step, so its row is online and Connect is open without a Refresh.
    #[test]
    fn host_paired_by_typed_address_is_online() {
        let mut config = AppConfig::default();
        let rows = rows_after_pairing(&mut config, &[], paired_host());
        let row = rows.iter().find(|r| r.unique_id == "ABCDEF").unwrap();
        assert!(row.paired);
        assert!(row.online, "the newly paired Host shows as offline");
    }

    #[test]
    fn other_saved_hosts_keep_their_state() {
        let mut config = AppConfig::default();
        config.upsert_host(SavedHost {
            name: "other".into(),
            unique_id: "OTHER".into(),
            addresses: vec!["10.0.0.9:47989".into()],
            paired: true,
            mac: None,
        });
        let rows = rows_after_pairing(&mut config, &[], paired_host());
        let other = rows.iter().find(|r| r.unique_id == "OTHER").unwrap();
        assert!(!other.online);
    }
}
