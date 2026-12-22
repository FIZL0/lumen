//! The Host's applist for Host details' App row ([`crate::app_choice`]): asked for when the details of a paired
//! Host open, and refreshed by every connect.

use super::LumenApp;
use super::UserEvent;
use crate::app_choice;

impl LumenApp {
    /// Reads the app titles of the Host with this key in the background; [`LumenApp::on_apps`] takes them.
    pub(super) fn list_apps(&mut self, key: String) {
        let Some(host) = self.saved_host(&key) else {
            return;
        };
        if !host.paired || host.unique_id.is_empty() {
            return;
        }
        let (store, config, proxy) = (self.store.clone(), self.config.clone(), self.proxy.clone());
        self.runtime.spawn(async move {
            let result = app_choice::list_apps(&store, &config, &host)
                .await
                .map_err(String::from);
            let _ = proxy.send_event(UserEvent::Apps(host.unique_id, result));
        });
    }

    /// The Host with this `uniqueid` listed these apps, or could not be asked.
    pub(super) fn on_apps(&mut self, unique_id: String, result: Result<Vec<String>, String>) {
        match result {
            Ok(titles) => {
                self.hosts_screen.apps.insert(unique_id, titles);
            }
            // The App row keeps what it showed: Desktop (default), or the saved choice.
            Err(e) => tracing::debug!("applist of {unique_id}: {e}"),
        }
        self.redraw();
    }
}
