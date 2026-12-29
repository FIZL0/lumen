//! The Host list and what starts from it: discovery, pairing, Wake and connecting.

use lumen_proto::discover::DiscoveredHost;
use lumen_proto::http::App;

use super::ui::connecting::Connect;
use super::ui::hosts::HostsAction;
use super::{LumenApp, Screen, UserEvent, look_again, paired, ui};
use crate::config::{AppConfig, SavedHost};
use crate::app_choice;
use crate::hosts::{self, ConnectError, Connected, PairTarget};
use crate::session::AfterStream;

/// The saved, paired Host that `target` names: its name, its `uniqueid` or one of its addresses.
pub(super) fn find_saved(config: &AppConfig, target: &str) -> Option<String> {
    let joined = lumen_proto::discover::parse_address(target)
        .ok()
        .map(|(h, p)| hosts::join_address(&h, p));
    config
        .hosts
        .iter()
        .find(|h| {
            h.paired
                && (h.name.eq_ignore_ascii_case(target)
                    || h.unique_id == target
                    || joined.as_ref().is_some_and(|j| h.addresses.contains(j)))
        })
        .map(|h| h.unique_id.clone())
}

impl LumenApp {
    pub(super) fn refresh(&mut self) {
        self.hosts_screen.searching = true;
        let config = self.config.clone();
        // The UI lab looks for its fake Hosts only.
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        let lab = self.lab.as_ref().map(|l| l.lab().discover_config(&config));
        #[cfg(any(target_os = "ios", target_os = "android"))]
        let lab: Option<lumen_proto::discover::DiscoverConfig> = None;
        let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            let found = match lab {
                Some(lab) => lumen_proto::discover::discover(&lab).await,
                None => hosts::discover_hosts(&config).await,
            };
            let _ = proxy.send_event(UserEvent::Discovered(found));
        });
    }

    /// A look for Hosts ended: look again now, a little later, or not ([`look_again`]).
    pub(super) fn after_look(&mut self) {
        let on_host_list = matches!(self.screen, Screen::Hosts);
        let found_nearby = self.discovered.iter().any(|d| {
            d.addresses
                .iter()
                .any(|a| matches!(a.source, lumen_proto::discover::Source::Mdns))
        });
        self.look_again.on_found(&self.discovered);
        let next = self.look_again.on_look_ended(on_host_list, found_nearby);
        self.look_next(next);
    }

    /// The wait before the next look for Hosts is over.
    pub(super) fn on_look_wait_ended(&mut self) {
        let on_host_list = matches!(self.screen, Screen::Hosts);
        let searching = self.hosts_screen.searching;
        let next = self.look_again.on_wait_ended(on_host_list, searching);
        self.look_next(next);
    }

    fn look_next(&mut self, next: look_again::Next) {
        match next {
            look_again::Next::Now => {
                self.refresh();
                self.redraw();
            }
            look_again::Next::Later => {
                let proxy = self.proxy.clone();
                self.runtime.spawn(async move {
                    tokio::time::sleep(look_again::LOOK_AGAIN_AFTER).await;
                    let _ = proxy.send_event(UserEvent::LookAgain);
                });
            }
            look_again::Next::Stop => {}
        }
    }

    pub(super) fn start_pairing(&mut self, address: String) {
        let pin = hosts::generate_pin();
        let (store, config, proxy, p) = (
            self.store.clone(),
            self.config.clone(),
            self.proxy.clone(),
            pin.clone(),
        );
        let target = PairTarget::new(&self.rows, &address);
        // The first pairing makes lumen's client certificate before it asks the Host to pair, and the Host refuses
        // a PIN typed before that: the PIN shows once it is made, and once one of several addresses answered.
        let pin_ready = self.store.has_identity() && target.addresses.len() == 1;
        let task = self.runtime.spawn(async move {
            let result = match hosts::address_to_pair(&config, &target).await {
                Ok(addr) => {
                    if !pin_ready {
                        // An error comes back from pair_host, which asks for the certificate again.
                        let _ = store.identity();
                        let _ = proxy.send_event(UserEvent::PinReady(p.clone(), addr.clone()));
                    }
                    hosts::pair_host(&store, &config, &addr, &p).await
                }
                Err(e) => Err(e),
            };
            let _ = proxy.send_event(UserEvent::Paired(result));
        });
        let host = self
            .rows
            .iter()
            .find(|r| r.addresses.contains(&address))
            .map(|r| r.name.clone())
            .unwrap_or_else(|| address.clone());
        self.screen = Screen::Pairing {
            host,
            address,
            pin: Some(pin),
            pin_ready,
            task,
        };
    }

    /// Pairs with Apollo's one-time PIN instead of the PIN shown: the PIN pairing is given up (its cancel
    /// request goes to the Host) and a one-time PIN pairing starts on the same Host.
    pub(super) fn start_one_time_pin_pairing(&mut self, otp: String, passphrase: String) {
        let Screen::Pairing {
            host,
            address,
            task: pin_task,
            ..
        } = std::mem::replace(&mut self.screen, Screen::Hosts)
        else {
            return;
        };
        pin_task.abort();
        let (store, config, proxy) = (self.store.clone(), self.config.clone(), self.proxy.clone());
        let target = PairTarget::new(&self.rows, &address);
        let task = self.runtime.spawn(async move {
            // Once the PIN pairing is dropped its cancel request is on its way; the one-time PIN pairing
            // waits for it (lumen_proto::pair), so it cannot end the new session on the Host.
            let _ = pin_task.await;
            let result = match hosts::address_to_pair(&config, &target).await {
                Ok(addr) => {
                    hosts::pair_host_otp(&store, &config, &addr, &otp, &passphrase).await
                }
                Err(e) => Err(e),
            };
            let _ = proxy.send_event(UserEvent::Paired(result));
        });
        self.screen = Screen::Pairing {
            host,
            address,
            pin: None,
            pin_ready: false,
            task,
        };
        self.redraw();
    }

    pub(super) fn saved_host(&self, key: &str) -> Option<SavedHost> {
        self.config.host(key).cloned().or_else(|| {
            let row = self.rows.iter().find(|r| {
                r.unique_id == key || r.addresses.first().map(String::as_str) == Some(key)
            })?;
            Some(SavedHost {
                name: row.name.clone(),
                unique_id: row.unique_id.clone(),
                addresses: row.addresses.clone(),
                paired: row.paired,
                mac: row.mac.map(|m| m.to_string()),
            })
        })
    }

    /// Connects to the Host with this key: the connecting HUD shows until the Stream's first picture does.
    pub(super) fn start_connect(&mut self, key: String) {
        let Some(host) = self.saved_host(&key) else {
            return;
        };
        let name = Some(host.name).filter(|n| !n.is_empty());
        let name = name.or(host.addresses.into_iter().next());
        let ending = self.closing.as_ref().is_some_and(|(_, k)| *k == key);
        self.connect = Some(Connect::new(key, name.unwrap_or_default()));
        self.screen = Screen::Connecting;
        // Else `on_closed` goes on with it.
        if !ending {
            self.reach_host();
        }
    }

    /// Asks the Host being connected to for the app to stream.
    fn reach_host(&mut self) {
        let Some(mut host) = self
            .connect
            .as_ref()
            .and_then(|c| self.saved_host(c.key()))
        else {
            return;
        };
        // Discovery may know more addresses (a LAN address and a Tailscale one): try them all.
        if let Some(row) = self.rows.iter().find(|r| r.unique_id == host.unique_id) {
            for a in &row.addresses {
                if !host.addresses.contains(a) {
                    host.addresses.push(a.clone());
                }
            }
        }
        let (store, config, proxy) = (self.store.clone(), self.config.clone(), self.proxy.clone());
        let saved = app_choice::saved_app(&config.settings, &host.unique_id).map(str::to_string);
        self.generation += 1;
        let generation = self.generation;
        let task = self.runtime.spawn(async move {
            let result = async {
                let connected = hosts::connect(&store, &config, &host).await?;
                let (app, titles) =
                    app_choice::app_to_stream(&connected.client, saved.as_deref()).await?;
                // Host details offers what the Host lists now.
                let _ = proxy.send_event(UserEvent::Apps(host.unique_id.clone(), Ok(titles)));
                Ok::<_, ConnectError>((connected, app))
            }
            .await;
            let _ = proxy.send_event(UserEvent::Connected(generation, result));
        });
        if let Some(connect) = &mut self.connect {
            connect.set_task(task);
        }
    }

    /// The person gave the connect up before the first picture (or closed the alert of a failed one).
    pub(super) fn cancel_connect(&mut self) {
        let connect = self.connect.take();
        // The Stream was being set up already: end it as End Stream does, but go back to the Host list at once.
        if let (Some(connect), Screen::Stream(s)) = (connect, &mut self.screen) {
            if let Some(session) = &s.session {
                session.stop(true);
                self.closing = Some((s.generation, connect.key().to_string()));
            }
            let unique_id = &s.connected.info.unique_id;
            self.look_again.on_stream_end(unique_id, &AfterStream::End(None));
            self.end_stream(None);
        }
        self.screen = Screen::Hosts;
        // Nothing of the failure stays on the Host list.
        self.hosts_screen.message = None;
        self.redraw();
    }

    /// The connect, or the Stream it was setting up, failed before the first picture. `why` goes to the log as well
    /// as the alert, so it never holds a PIN, a certificate or a key.
    pub(super) fn connect_failed(&mut self, why: String) {
        // scripts/network-drop-check.sh looks for these words.
        tracing::warn!("the connect failed before the first picture: {why}");
        self.screen = Screen::Hosts;
        if let Some(connect) = &mut self.connect {
            connect.fail(why);
        }
        self.redraw();
    }

    /// The Host being connected to gave no Stream, so it may be off: its row shows that, and when it is back.
    fn look_after_failed_connect(&mut self) {
        let host = self.connect.as_ref().and_then(|c| self.saved_host(c.key()));
        if let Some(host) = host {
            let searching = self.hosts_screen.searching;
            let next = self.look_again.on_connect_failed(&host.unique_id, searching);
            self.look_next(next);
        }
    }

    /// A request to the Host with this `uniqueid` got a 401: its row is not paired any more. While lumen connects
    /// to it, that failed, and the alert offers Pair.
    pub(super) fn host_forgot_us(&mut self, unique_id: &str) {
        self.rows = hosts::host_forgot_us(&mut self.config, &self.discovered, unique_id);
        // Not save_config: it would rebuild the rows from discovery alone.
        if let Err(e) = self.store.save(&self.config) {
            self.hosts_screen.message = Some(format!("Could not save settings: {e}"));
        }
        if self.connecting() {
            tracing::warn!("the connect failed before the first picture: {}", hosts::FORGOT_US);
            self.screen = Screen::Hosts;
            if let Some(connect) = &mut self.connect {
                connect.fail_forgotten();
            }
        }
        self.redraw();
    }

    /// The alert's Pair, after a connect to a Host that no longer knows this Client.
    pub(super) fn pair_again(&mut self) {
        let key = self.connect.as_ref().map(|c| c.key().to_string());
        self.cancel_connect();
        let host = key.and_then(|k| self.saved_host(&k));
        if let Some(address) = host.and_then(|h| h.addresses.into_iter().next()) {
            self.start_pairing(address);
        }
    }

    /// A Stream ended: when it was the cancelled one a new connect waits for, that goes on now.
    pub(super) fn on_closed(&mut self, generation: u64) {
        if self.closing.take_if(|(g, _)| *g == generation).is_some()
            && matches!(self.screen, Screen::Connecting)
            && self.connect.as_ref().is_some_and(|c| !c.has_task())
        {
            self.reach_host();
        }
    }

    /// Sends Wake to the offline Host of the row with this key; the Host list says how it went.
    pub(super) fn start_wake(&mut self, key: String) {
        let Some(row) = self
            .rows
            .iter()
            .find(|r| r.unique_id == key || r.addresses.first().map(String::as_str) == Some(&key))
            .cloned()
        else {
            return;
        };
        let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            let result = hosts::wake_host(&row).await;
            let _ = proxy.send_event(UserEvent::Woke(row.unique_id, row.name, result));
        });
    }

    pub(super) fn hosts_action(&mut self, action: HostsAction) {
        self.hosts_screen.message = None;
        match action {
            HostsAction::Refresh => self.refresh(),
            HostsAction::Pair(address) => self.start_pairing(address),
            HostsAction::PairOneTimePin(address) => {
                self.start_pairing(address);
                // The pairing sheet opens on Apollo's one-time PIN form instead of the PIN.
                if let Screen::Pairing { pin: Some(pin), .. } = &self.screen {
                    ui::pair::open_one_time_pin_form(&self.egui_ctx, pin);
                }
            }
            HostsAction::Add(address) => match lumen_proto::discover::parse_address(&address) {
                Ok((host, port)) => {
                    let joined = hosts::join_address(&host, port);
                    self.config.upsert_host(SavedHost {
                        name: String::new(),
                        unique_id: String::new(),
                        addresses: vec![joined],
                        paired: false,
                        mac: None,
                    });
                    self.hosts_screen.address.clear();
                    self.save_config();
                    self.refresh();
                }
                Err(e) => self.hosts_screen.message = Some(e.to_string()),
            },
            HostsAction::Connect(key) => self.start_connect(key),
            HostsAction::Forget(key) => {
                self.look_again.stop_waiting_for(&key);
                if self.config.remove_host(&key) {
                    let _ = self.store.remove_host_cert(&key);
                } else {
                    self.config
                        .hosts
                        .retain(|h| h.addresses.first() != Some(&key));
                }
                self.save_config();
            }
            HostsAction::Wake(key) => self.start_wake(key),
            HostsAction::ListApps(key) => self.list_apps(key),
            HostsAction::SettingsChanged => self.save_config(),
        }
        self.redraw();
    }

    /// A look for Hosts ended with these.
    pub(super) fn on_discovered(&mut self, found: Vec<DiscoveredHost>) {
        self.hosts_screen.searching = false;
        self.hosts_screen.looked = true;
        // Saved Hosts learn their uniqueid and name when they answer.
        for d in &found {
            let addresses: Vec<String> = d
                .addresses
                .iter()
                .map(|a| hosts::join_address(&a.address, a.port))
                .collect();
            self.config
                .learn_host(&d.unique_id, &d.info.hostname, &addresses);
        }
        self.discovered = found;
        self.save_config();
        self.redraw();
        self.after_look();
    }

    /// The pairing with this PIN can take it on the Host now, at `answers`: its sheet shows both. The event of a pairing given up
    /// while its certificate was made changes nothing.
    pub(super) fn on_pin_ready(&mut self, ready: &str, answers: String) {
        if let Screen::Pairing {
            address,
            pin,
            pin_ready,
            ..
        } = &mut self.screen
            && pin.as_deref() == Some(ready)
        {
            *pin_ready = true;
            *address = answers;
            self.redraw();
        }
    }

    /// A pairing ended.
    pub(super) fn on_paired(&mut self, result: Result<SavedHost, String>) {
        if !matches!(self.screen, Screen::Pairing { .. }) {
            return;
        }
        self.screen = Screen::Hosts;
        match result {
            Ok(host) => {
                // Add a computer is done with it; a failed Pair keeps it, to be corrected.
                self.hosts_screen.address.clear();
                self.hosts_screen.message = Some(format!("Paired with {}", host.name));
                // Not save_config: it would rebuild the rows from discovery alone.
                self.rows = paired::rows_after_pairing(&mut self.config, &self.discovered, host);
                if let Err(e) = self.store.save(&self.config) {
                    self.hosts_screen.message = Some(format!("Could not save settings: {e}"));
                }
                // Discovery now looks at the saved address too, so the row stays online.
                self.refresh();
            }
            Err(why) => {
                // The errors of a Pairing never hold its PIN, a certificate or a key.
                tracing::warn!("the Pairing failed: {why}");
                self.hosts_screen.message = Some(ui::connecting::pairing_failed(&why));
            }
        }
        self.redraw();
    }

    /// Wake was sent, or could not be. Once sent, lumen looks for the Host until it answers.
    pub(super) fn on_woke(&mut self, unique_id: &str, name: String, result: Result<usize, String>) {
        // Forgotten while Wake was on its way: there is nothing to look for.
        if self.config.host(unique_id).is_none() {
            return;
        }
        self.hosts_screen.message = Some(match result {
            Ok(_) => {
                let next = self.look_again.on_wake_sent(unique_id);
                self.look_next(next);
                format!(
                    "Wake sent to {name} ({}). It shows as on here once it has started.",
                    hosts::WAKE_LAN_ONLY
                )
            }
            Err(e) => format!("Could not wake {name}: {e}"),
        });
        self.redraw();
    }

    /// The Host answered a connect, with the app to stream.
    pub(super) fn on_connected(
        &mut self,
        generation: u64,
        result: Result<(Connected, App), ConnectError>,
    ) {
        // The answer to a connect given up since is for nobody.
        if !matches!(self.screen, Screen::Connecting) || generation != self.generation {
            return;
        }
        match result {
            Ok((connected, app)) => {
                // Over pinned HTTPS the Host gives its MAC: keep it for Wake.
                if self
                    .config
                    .remember_mac(&connected.info.unique_id, connected.info.mac.as_deref())
                {
                    self.save_config();
                }
                self.begin_stream(connected, app)
            }
            Err(ConnectError::ForgotUs) => {
                let key = self.connect.as_ref().map(|c| c.key().to_string());
                let host = key.and_then(|k| self.saved_host(&k));
                self.host_forgot_us(&host.map(|h| h.unique_id).unwrap_or_default());
            }
            Err(ConnectError::Other(why)) => {
                self.connect_failed(why);
                self.look_after_failed_connect();
            }
        }
        self.redraw();
    }
}
