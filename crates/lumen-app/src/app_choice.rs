//! Which app a Host streams: the person's choice per Host in Host details, else Desktop.
//!
//! The choice is saved by the app's title (what the Host's applist shows and the person picked), in
//! [`Settings::app_hosts`] under the Host's `uniqueid`. A saved app the Host no longer lists falls back to
//! Desktop, as if nothing was chosen.

use lumen_proto::HostClient;
use lumen_proto::http::App;

use crate::config::{AppConfig, ConfigStore, SavedHost, Settings};
use crate::hosts::{self, ConnectError};

/// What the app row of Host details shows when no app is chosen.
pub const DEFAULT_LABEL: &str = "Desktop (default)";

/// The app saved for the Host with this `uniqueid`, if the person chose one.
pub fn saved_app<'a>(settings: &'a Settings, unique_id: &str) -> Option<&'a str> {
    settings.app_hosts.get(unique_id).map(String::as_str)
}

/// Saves the Host's app choice; `None` makes it stream Desktop again. True when it changed.
pub fn set_app(settings: &mut Settings, unique_id: &str, app: Option<String>) -> bool {
    let before = settings.app_hosts.get(unique_id).cloned();
    if before == app {
        return false;
    }
    match app {
        Some(title) => {
            settings.app_hosts.insert(unique_id.to_string(), title);
        }
        None => {
            settings.app_hosts.remove(unique_id);
        }
    }
    true
}

/// The app to stream from `apps`: the saved one when the Host still lists it (same title, else the same title
/// in another case), else Desktop, else the first app.
pub fn pick_app<'a>(apps: &'a [App], saved: Option<&str>) -> Option<&'a App> {
    let listed = || apps.iter().filter(|a| !a.is_permission_denied());
    let chosen = saved.and_then(|title| {
        listed()
            .find(|a| a.title == title)
            .or_else(|| listed().find(|a| a.title.eq_ignore_ascii_case(title)))
    });
    let default = || {
        listed()
            .find(|a| a.title.eq_ignore_ascii_case("Desktop"))
            .or_else(|| listed().next())
    };
    // Only Apollo's placeholder: it is what Desktop was before an app could be chosen.
    chosen
        .or_else(default)
        .or_else(|| hosts::pick_desktop(apps))
}

/// What the default streams, as the app row names it: "Desktop (default)", or the Host's first app when `known`
/// lists no Desktop.
pub fn default_label(known: Option<&[String]>) -> String {
    let list = known.unwrap_or_default();
    match list.first() {
        Some(first) if !list.iter().any(|t| t.eq_ignore_ascii_case("Desktop")) => {
            format!("{first} (default)")
        }
        _ => DEFAULT_LABEL.to_string(),
    }
}

/// The titles Host details offers, in the Host's order: every app it lists but Apollo's placeholder for a
/// Client that may not see the list.
pub fn choices(apps: &[App]) -> Vec<String> {
    apps.iter()
        .filter(|a| !a.is_permission_denied())
        .map(|a| a.title.clone())
        .collect()
}

/// What the app row shows for this saved choice: the default's label with none, the title when `known` lists
/// it (or no list is known yet), else the title marked as gone, which streams the default.
pub fn label(saved: Option<&str>, known: Option<&[String]>) -> String {
    match (saved, known) {
        (None, _) => default_label(known),
        (Some(title), Some(list)) if !list.iter().any(|t| t.eq_ignore_ascii_case(title)) => {
            let default = default_label(known);
            let default = default.trim_end_matches(" (default)");
            format!("{title} (gone: {default})")
        }
        (Some(title), _) => title.to_string(),
    }
}

/// Asks the connected Host for its applist and picks the app to stream with the saved choice. Returns the app
/// and the titles to offer in Host details.
pub async fn app_to_stream(
    client: &HostClient,
    saved: Option<&str>,
) -> Result<(App, Vec<String>), ConnectError> {
    let apps = client.app_list().await?;
    let app = pick_app(&apps, saved)
        .cloned()
        .ok_or_else(|| ConnectError::from("the Host lists no app".to_string()))?;
    Ok((app, choices(&apps)))
}

/// Reaches the paired Host and reads the titles Host details offers.
pub async fn list_apps(
    store: &ConfigStore,
    config: &AppConfig,
    host: &SavedHost,
) -> Result<Vec<String>, ConnectError> {
    let connected = hosts::connect(store, config, host).await?;
    let apps = connected.client.app_list().await?;
    Ok(choices(&apps))
}
