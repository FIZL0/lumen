//! Apollo's Host commands (docs/protocol.md section 9.4): named commands the Host's owner set up, such as
//! "Lock screen" or "Sleep". `/serverinfo` over HTTPS lists them as `<ServerCommand>` elements (only for a
//! Client with the `server_cmd` permission; [`crate::ServerInfo::server_commands`]), and the index in that list
//! is the command's id. To run one, the Client sends control message `0x3000` on the server-control ENet
//! channel with the index in its first byte (`APO stream.cpp` `IDX_EXEC_SERVER_CMD`). The Host sends no reply;
//! an index past its list, or a Client without the permission, is ignored there.
//!
//! Plain Sunshine lists no commands and has no such message.

use crate::control::{ControlError, ControlStream};
use crate::http::ServerInfo;

/// The control message that runs a Host command (Apollo protocol extension).
pub const EXEC_SERVER_COMMAND: u16 = 0x3000;
/// The ENet channel for server-control messages (`CTRL_CHANNEL_SERVERCTL`).
pub const SERVER_CONTROL_CHANNEL: u8 = 0x08;
/// Apollo's `PERM::server_cmd` bit in the serverinfo `Permission` mask (section 9.2).
pub const PERMISSION_BIT: u32 = 0x0010_0000;

/// One of the Host's commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostCommand {
    /// Its id: its place in the Host's list.
    pub index: u8,
    pub name: String,
}

/// The commands a Host offers this Client, in the Host's order. Empty for Sunshine, for an Apollo Host with
/// none set up, and when the Host denies this Client the `server_cmd` permission. The id is one byte, so a
/// list longer than 256 is cut there.
pub fn list(info: &ServerInfo) -> Vec<HostCommand> {
    if info.permission.is_some_and(|p| p & PERMISSION_BIT == 0) {
        return Vec::new();
    }
    info.server_commands
        .iter()
        .zip(0..=u8::MAX)
        .map(|(name, index)| HostCommand {
            index,
            name: name.clone(),
        })
        .collect()
}

/// The `0x3000` payload: the index, then three zero bytes, as Artemis sends it (Apollo reads the first byte).
pub fn payload(index: u8) -> [u8; 4] {
    [index, 0, 0, 0]
}

/// Asks the Host to run its command `index` (reliable, on the server-control channel). Nothing comes back.
pub fn run(control: &ControlStream, index: u8) -> Result<(), ControlError> {
    control.send(
        SERVER_CONTROL_CHANNEL,
        EXEC_SERVER_COMMAND,
        payload(index).to_vec(),
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::ControlCipher;
    use crate::rtsp::{Origin, gcm, gcm_iv};
    use aes_gcm::aead::AeadInPlace;
    use aes_gcm::{Nonce, Tag};
    use lumen_crypto::AesKey;

    /// A synthetic Apollo serverinfo reply over HTTPS, shaped as `APO nvhttp.cpp` writes it.
    fn reply(permission: u32) -> String {
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<root status_code="200">
<hostname>desk</hostname>
<appversion>7.1.431.-1</appversion>
<GfeVersion>3.23.0.74</GfeVersion>
<uniqueid>0123456789ABCDEF</uniqueid>
<HttpsPort>47984</HttpsPort>
<ExternalPort>47989</ExternalPort>
<mac>00:11:22:33:44:55</mac>
<ServerCommand>Lock screen</ServerCommand>
<ServerCommand>Sleep</ServerCommand>
<ServerCommand>Restart Explorer</ServerCommand>
<Permission>{permission}</Permission>
<PairStatus>1</PairStatus>
<currentgame>0</currentgame>
<state>SUNSHINE_SERVER_FREE</state>
</root>"#
        )
    }

    #[test]
    fn server_commands_are_listed_with_their_index() {
        let info = ServerInfo::parse(&reply(0x001F_FFFF)).unwrap();
        let names: Vec<_> = list(&info).into_iter().map(|c| (c.index, c.name)).collect();
        assert_eq!(
            names,
            [
                (0, "Lock screen".to_string()),
                (1, "Sleep".into()),
                (2, "Restart Explorer".into())
            ]
        );
    }

    #[test]
    fn server_commands_are_hidden_without_the_permission() {
        let info = ServerInfo::parse(&reply(0x0000_0FFF)).unwrap();
        assert!(list(&info).is_empty());
    }

    #[test]
    fn server_commands_with_no_permission_field_are_listed() {
        let mut info = ServerInfo::parse(&reply(0x001F_FFFF)).unwrap();
        info.permission = None;
        assert_eq!(list(&info).len(), 3);
    }

    /// What the Host reads from the sealed message: opened as `APO stream.cpp` does, with the Client's IV.
    #[test]
    fn server_commands_message_carries_the_index() {
        let key = AesKey::from_bytes([7; 16]);
        let sealed = ControlCipher::new(&key).seal(EXEC_SERVER_COMMAND, &payload(2));
        assert_eq!(&sealed[0..2], &[0x01, 0x00], "the encrypted envelope");
        let seq = u32::from_le_bytes(sealed[4..8].try_into().unwrap());
        let tag = Tag::from_slice(&sealed[8..24]);
        let mut inner = sealed[24..].to_vec();
        let iv = gcm_iv(seq, Origin::Client, b'C');
        gcm(&key)
            .decrypt_in_place_detached(Nonce::from_slice(&iv), &[], &mut inner, tag)
            .unwrap();
        assert_eq!(&inner[0..2], &0x3000u16.to_le_bytes(), "message type");
        assert_eq!(&inner[2..4], &4u16.to_le_bytes(), "payload length");
        assert_eq!(inner[4], 2, "Apollo reads the index from the first byte");
        assert_eq!(&inner[4..], &[2, 0, 0, 0]);
    }
}
