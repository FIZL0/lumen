//! The UI lab, `lumen --lab` (desktop builds only): the real app window, with a switch between the phone and the
//! desktop layout, against fake Hosts that run inside lumen ([`host`]). A Lab window beside it lists the fake Hosts,
//! adds and removes them, types the PIN at a Host while pairing, and files what the person types as a task with a
//! picture of the screen ([`prompt`]).
//!
//! Everything the lab keeps is in a dir of its own (`~/.config/lumen-lab` on Linux), never in the person's
//! `lumen.toml`: `lab.toml` holds the fake Hosts, `app/` is the config dir the app runs with, and `hosts/<uniqueid>/`
//! holds each fake Host's certificate.
//!
//! Fake Hosts are found the way a real one is: each listens on 127.0.0.1, and the lab's discovery probes their
//! addresses as added addresses (no mDNS, no Tailscale), so a Host that is on shows under Found nearby until it is
//! paired and saved, then under My computers; one that is off answers nothing and shows offline.

pub mod host;
pub mod panel;
pub mod pattern;
pub mod prompt;

use std::collections::HashMap;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lumen_crypto::ClientIdentity;
use lumen_proto::discover::{DiscoverConfig, TailscaleSource};
use lumen_proto::http::{hex, unhex};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};

use crate::config::{AppConfig, ConfigStore, SavedHost};

pub use host::{FakeHost, FakeHostSpec, HostKind};

/// The lab's state file, in [`LabStore::root`].
pub const LAB_FILE: &str = "lab.toml";

/// Which layout the app window shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// iPhone-sized, with the phone's safe areas, and the mouse acting as a finger.
    Phone,
    #[default]
    Desktop,
}

impl Layout {
    pub fn label(self) -> &'static str {
        match self {
            Layout::Phone => "phone",
            Layout::Desktop => "desktop",
        }
    }
}

/// One fake Host as `lab.toml` keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabHost {
    pub name: String,
    pub unique_id: String,
    #[serde(default)]
    pub kind: HostKind,
    /// On: it answers. Off: nothing listens on its port.
    #[serde(default = "yes")]
    pub online: bool,
    /// A slow link: slow replies, a low frame rate and lost packets.
    #[serde(default)]
    pub slow: bool,
    /// Its HTTP port on 127.0.0.1, kept so a saved Host is found at the same address next time.
    pub http_port: u16,
    /// The Clients paired with it: their certificates (DER), in hex.
    #[serde(default)]
    pub paired_clients: Vec<String>,
}

fn yes() -> bool {
    true
}

/// `lab.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabConfig {
    #[serde(default)]
    pub layout: Layout,
    #[serde(default)]
    pub hosts: Vec<LabHost>,
}

/// What Add fake Host asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewHost {
    pub name: String,
    pub kind: HostKind,
    pub online: bool,
    /// Already paired with this lumen: it shows under My computers and connects straight away.
    pub paired: bool,
    pub slow: bool,
}

impl Default for NewHost {
    fn default() -> Self {
        NewHost {
            name: String::new(),
            kind: HostKind::Sunshine,
            online: true,
            paired: false,
            slow: false,
        }
    }
}

/// The lab's dir and the files in it.
#[derive(Clone, Debug)]
pub struct LabStore {
    root: PathBuf,
}

impl LabStore {
    /// The platform's config dir for `lumen-lab` (`~/.config/lumen-lab` on Linux): beside lumen's, never in it.
    pub fn platform() -> Result<LabStore, String> {
        let dirs = directories::ProjectDirs::from("", "", "lumen-lab").ok_or("no config dir on this system")?;
        Ok(LabStore::at(dirs.config_dir()))
    }

    pub fn at(root: impl Into<PathBuf>) -> LabStore {
        LabStore { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn lab_path(&self) -> PathBuf {
        self.root.join(LAB_FILE)
    }

    /// The config store the app runs with in the lab.
    pub fn app_store(&self) -> ConfigStore {
        ConfigStore::at(self.root.join("app"))
    }

    /// Where the lab keeps pictures filed with a prompt.
    pub fn pictures_dir(&self) -> PathBuf {
        self.root.join("pictures")
    }

    fn host_dir(&self, unique_id: &str) -> PathBuf {
        let safe: String = unique_id
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
            .collect();
        self.root.join("hosts").join(safe)
    }

    /// The fake Host's own certificate and key, made the first time.
    pub fn host_identity(&self, unique_id: &str) -> Result<ClientIdentity, String> {
        ClientIdentity::load_or_generate(&self.host_dir(unique_id)).map_err(|e| e.to_string())
    }

    pub fn load(&self) -> Result<LabConfig, String> {
        match std::fs::read_to_string(self.lab_path()) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", self.lab_path().display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(LabConfig::default()),
            Err(e) => Err(format!("{}: {e}", self.lab_path().display())),
        }
    }

    pub fn save(&self, config: &LabConfig) -> Result<(), String> {
        std::fs::create_dir_all(&self.root).map_err(|e| e.to_string())?;
        let text = toml::to_string(config).map_err(|e| e.to_string())?;
        std::fs::write(self.lab_path(), text).map_err(|e| e.to_string())
    }
}

/// A new fake Host's `uniqueid`, in the form Sunshine uses.
fn new_unique_id() -> String {
    let mut b = [0u8; 16];
    OsRng.fill_bytes(&mut b);
    let h = hex(&b).to_uppercase();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// The fake Hosts: what `lab.toml` lists, and the ones that are on, running.
pub struct Lab {
    store: LabStore,
    pub config: LabConfig,
    running: HashMap<String, FakeHost>,
    /// Why a fake Host did not start, by `uniqueid`.
    pub errors: HashMap<String, String>,
    waker: Arc<dyn Fn() + Send + Sync>,
    /// `lab.toml` as last written.
    written: Option<LabConfig>,
}

impl Lab {
    /// Reads `lab.toml` and starts the fake Hosts that are on. `waker` is called when a fake Host's state that the
    /// lab panel shows changes.
    pub fn open(store: LabStore, waker: Arc<dyn Fn() + Send + Sync>) -> Result<Lab, String> {
        let config = store.load()?;
        let mut lab = Lab {
            store,
            config,
            running: HashMap::new(),
            errors: HashMap::new(),
            waker,
            written: None,
        };
        let ids: Vec<String> = lab.config.hosts.iter().filter(|h| h.online).map(|h| h.unique_id.clone()).collect();
        for id in ids {
            lab.start(&id);
        }
        Ok(lab)
    }

    pub fn store(&self) -> &LabStore {
        &self.store
    }

    pub fn hosts(&self) -> &[LabHost] {
        &self.config.hosts
    }

    /// The running fake Host with this `uniqueid`.
    pub fn fake(&self, unique_id: &str) -> Option<&FakeHost> {
        self.running.get(unique_id)
    }

    fn start(&mut self, unique_id: &str) {
        self.start_on(unique_id, None);
    }

    /// Starts a fake Host on `http`, or on the port `lab.toml` has for it.
    fn start_on(&mut self, unique_id: &str, http: Option<TcpListener>) {
        let Some(h) = self.config.hosts.iter().find(|h| h.unique_id == unique_id).cloned() else {
            return;
        };
        let started = self.store.host_identity(&h.unique_id).and_then(|identity| {
            let spec = FakeHostSpec {
                name: h.name.clone(),
                unique_id: h.unique_id.clone(),
                kind: h.kind,
                slow: h.slow,
            };
            let paired = h.paired_clients.iter().filter_map(|c| unhex(c)).collect();
            let identity = Arc::new(identity);
            match http {
                Some(http) => FakeHost::start_on(spec, identity, http, paired),
                None => FakeHost::start(spec, identity, h.http_port, paired),
            }
            .map_err(|e| format!("could not start on port {}: {e}", h.http_port))
        });
        match started {
            Ok(fake) => {
                fake.set_waker(self.waker.clone());
                self.errors.remove(unique_id);
                self.running.insert(h.unique_id, fake);
            }
            Err(e) => {
                self.errors.insert(h.unique_id, e);
            }
        }
    }

    /// Copies what the running Hosts paired with into `lab.toml`, and saves it when that changed anything.
    pub fn save(&mut self) -> Result<(), String> {
        for h in &mut self.config.hosts {
            if let Some(fake) = self.running.get(&h.unique_id) {
                h.paired_clients = fake.paired_clients().iter().map(|c| hex(c)).collect();
            }
        }
        if self.written.as_ref() == Some(&self.config) {
            return Ok(());
        }
        self.store.save(&self.config)?;
        self.written = Some(self.config.clone());
        Ok(())
    }

    /// Adds a fake Host. A paired one is also saved in the app's config (`app_store`, `app`), with its certificate,
    /// as pairing would have saved it.
    pub fn add(&mut self, new: &NewHost, app_store: &ConfigStore, app: &mut AppConfig) -> Result<String, String> {
        let name = new.name.trim();
        let name = if name.is_empty() {
            format!("{}-{}", new.kind.label().to_lowercase(), self.config.hosts.len() + 1)
        } else {
            name.to_string()
        };
        let unique_id = new_unique_id();
        let identity = self.store.host_identity(&unique_id)?;
        // Kept bound until the Host starts on it: making the app's key below can take seconds, and another program
        // could take the port meanwhile.
        let http = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let mut host = LabHost {
            name: name.clone(),
            unique_id: unique_id.clone(),
            kind: new.kind,
            online: new.online,
            slow: new.slow,
            http_port: http.local_addr().map_err(|e| e.to_string())?.port(),
            paired_clients: Vec::new(),
        };
        if new.paired {
            let client = app_store.identity().map_err(|e| e.to_string())?;
            host.paired_clients.push(hex(client.cert_der()));
            app_store
                .save_host_cert(&unique_id, identity.cert_der())
                .map_err(|e| e.to_string())?;
            app.upsert_host(SavedHost {
                name,
                unique_id: unique_id.clone(),
                addresses: vec![format!("127.0.0.1:{}", host.http_port)],
                paired: true,
                mac: None,
            });
            app_store.save(app).map_err(|e| e.to_string())?;
        }
        self.config.hosts.push(host);
        if new.online {
            self.start_on(&unique_id, Some(http));
        }
        self.save()?;
        Ok(unique_id)
    }

    /// Removes a fake Host, and the app's saved Host and certificate for it.
    pub fn remove(&mut self, unique_id: &str, app_store: &ConfigStore, app: &mut AppConfig) -> Result<(), String> {
        self.running.remove(unique_id);
        self.errors.remove(unique_id);
        self.config.hosts.retain(|h| h.unique_id != unique_id);
        if app.remove_host(unique_id) {
            app_store.save(app).map_err(|e| e.to_string())?;
        }
        let _ = app_store.remove_host_cert(unique_id);
        let _ = std::fs::remove_dir_all(self.store.host_dir(unique_id));
        self.save()
    }

    /// Turns a fake Host on (it starts answering) or off (it stops).
    pub fn set_online(&mut self, unique_id: &str, online: bool) -> Result<(), String> {
        // Its pairings go to lab.toml before it stops.
        self.save()?;
        if let Some(h) = self.config.hosts.iter_mut().find(|h| h.unique_id == unique_id) {
            h.online = online;
        }
        if online {
            self.start(unique_id);
        } else {
            self.running.remove(unique_id);
        }
        self.save()
    }

    /// Turns a fake Host's slow link on or off; a running Host starts again with it.
    pub fn set_slow(&mut self, unique_id: &str, slow: bool) -> Result<(), String> {
        self.save()?;
        if let Some(h) = self.config.hosts.iter_mut().find(|h| h.unique_id == unique_id) {
            h.slow = slow;
        }
        if self.running.remove(unique_id).is_some() {
            self.start(unique_id);
        }
        self.save()
    }

    /// Where the lab looks for Hosts: the app's saved addresses and every fake Host's, and nothing else (no mDNS,
    /// no Tailscale), so the lab never lists the person's real Hosts.
    pub fn discover_config(&self, app: &AppConfig) -> DiscoverConfig {
        let mut manual: Vec<String> = app.hosts.iter().flat_map(|h| h.addresses.iter().cloned()).collect();
        for h in &self.config.hosts {
            let address = format!("127.0.0.1:{}", h.http_port);
            if !manual.contains(&address) {
                manual.push(address);
            }
        }
        DiscoverConfig {
            mdns: None,
            tailscale: TailscaleSource::Off,
            manual,
            tailnet_names: Vec::new(),
            probe_timeout: std::time::Duration::from_secs(2),
            ..DiscoverConfig::default()
        }
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = self.save();
    }
}
