//! The Host's display list, for Hosts that offer one: Foundation-Sunshine answers `GET /displays` (HTTPS) with
//! JSON, and takes `display_name=<id>` (with `useVdd=0`) on `/launch` and `/resume` to stream that display
//! (see [`crate::http::LaunchRequest::display_name`]). Apollo and upstream Sunshine have no such list: they
//! answer `/displays` with an HTTP error, and a Client cannot pick their display.
//!
//! The reply (VoidLink `HostSettingsSwiftUI.swift fetchDisplays`):
//! `{"status_code": 200, "displays": [{"display_name", "friendly_name", "device_id", "is_primary", "is_virtual"}]}`.

use serde::Deserialize;

use crate::http::{HostClient, HostError, REQUEST_TIMEOUT};

/// One physical display of the Host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostDisplay {
    /// What to send as `display_name` on `/launch`: the device id, or the system name when there is none.
    pub id: String,
    /// The name to show: the friendly name, or the system name.
    pub name: String,
    pub primary: bool,
}

#[derive(Deserialize)]
struct Reply {
    status_code: Option<i64>,
    status_message: Option<String>,
    #[serde(default)]
    displays: Vec<Row>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Row {
    display_name: String,
    friendly_name: String,
    device_id: String,
    is_primary: bool,
    is_virtual: bool,
}

/// Reads a `/displays` reply. Virtual displays (the Host's own, made per Stream) and repeated ids are left out.
pub fn parse_displays(json: &str) -> Result<Vec<HostDisplay>, HostError> {
    let reply: Reply = serde_json::from_str(json).map_err(|_| HostError::Field("displays"))?;
    match reply.status_code {
        Some(200) => {}
        Some(code) => {
            return Err(HostError::Status {
                code: u32::try_from(code).unwrap_or(0),
                message: reply.status_message.unwrap_or_default(),
            });
        }
        None => return Err(HostError::Field("status_code")),
    }
    let mut out: Vec<HostDisplay> = Vec::new();
    for row in reply.displays {
        let id = if row.device_id.is_empty() {
            row.display_name.clone()
        } else {
            row.device_id
        };
        // Foundation's own virtual display does not always say so: it is also known by its name.
        let foundation_virtual = row.friendly_name.eq_ignore_ascii_case("Zako HDR")
            || id.eq_ignore_ascii_case("ZakoHDR")
            || row.display_name.eq_ignore_ascii_case("ZakoHDR");
        if id.is_empty() || row.is_virtual || foundation_virtual || out.iter().any(|d| d.id == id) {
            continue;
        }
        let name = if row.friendly_name.is_empty() {
            row.display_name
        } else {
            row.friendly_name
        };
        out.push(HostDisplay {
            id,
            name,
            primary: row.is_primary,
        });
    }
    Ok(out)
}

impl HostClient {
    /// `displays` (HTTPS): the Host's physical displays. An error from Hosts without a display list.
    pub async fn displays(&self) -> Result<Vec<HostDisplay>, HostError> {
        let body = self
            .get(true, "/displays", &[], Some(REQUEST_TIMEOUT))
            .await?;
        parse_displays(&body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_rows_and_skips_virtual_and_repeats() {
        let json = r#"{"status_code":200,"displays":[
            {"display_name":"\\\\.\\DISPLAY1","friendly_name":"Dell U2720Q","device_id":"{a}","is_primary":true},
            {"display_name":"\\\\.\\DISPLAY2","friendly_name":"","device_id":""},
            {"display_name":"ZakoHDR","friendly_name":"Zako HDR","device_id":"{v}","is_virtual":true},
            {"display_name":"\\\\.\\DISPLAY9","friendly_name":"Zako HDR","device_id":"{v2}"},
            {"display_name":"\\\\.\\DISPLAY1","device_id":"{a}"}
        ]}"#;
        let d = parse_displays(json).unwrap();
        assert_eq!(d.len(), 2);
        assert_eq!(
            d[0],
            HostDisplay {
                id: "{a}".into(),
                name: "Dell U2720Q".into(),
                primary: true
            }
        );
        assert_eq!(d[1].id, r"\\.\DISPLAY2");
        assert_eq!(d[1].name, r"\\.\DISPLAY2");
    }

    #[test]
    fn error_status_and_bad_json() {
        assert!(matches!(
            parse_displays(r#"{"status_code":503,"status_message":"busy"}"#),
            Err(HostError::Status { code: 503, .. })
        ));
        assert!(parse_displays("<root/>").is_err());
        assert!(parse_displays("{}").is_err());
    }
}
