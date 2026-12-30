//! The app's settings, its saved Hosts and the paired identity, kept in the platform config dir.
//!
//! Layout of the config dir (`ConfigStore::root`):
//!
//! * `lumen.toml`: settings and the Host list ([`AppConfig`]).
//! * `identity/`: the Client identity (certificate and private key, written private by lumen-crypto).
//! * `hosts/<uniqueid>.der`: each paired Host's certificate, pinned for HTTPS.
//! * `input.toml`: key combo bindings (lumen-input's file; missing means the defaults).
//! * `window.toml`: the desktop window's size and fullscreen ([`crate::shell::window_state`]).

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::frame_rate::FrameRateChoice;
use crate::host_combos::HostCombo;
use crate::more_settings::{
    CommandChoice, GrabChoice, MouseChoice, PrefixChoice, ScalingChoice, TouchChoice,
};
use crate::portrait::PortraitChoice;
use crate::resolution::ResolutionChoice;

/// The settings file inside the config dir.
pub const CONFIG_FILE: &str = "lumen.toml";
/// The identity dir inside the config dir.
pub const IDENTITY_DIR: &str = "identity";
/// The Host certificate dir inside the config dir.
pub const HOSTS_DIR: &str = "hosts";
/// lumen-input's bindings file inside the config dir.
pub const INPUT_FILE: &str = "input.toml";

/// Why the config could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("no config dir on this platform (no home directory?)")]
    NoConfigDir,
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path}: {message}")]
    Parse { path: PathBuf, message: String },
    #[error("{0}")]
    Crypto(String),
}

/// Which video codec to ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CodecChoice {
    /// HEVC when the Host offers it, else H.264. (AV1 joins once decoding it is checked on every platform.)
    #[default]
    Auto,
    H264,
    Hevc,
    Av1,
}

/// Which chroma to ask for: 4:4:4 keeps coloured text sharp, 4:2:0 needs less bitrate and decodes everywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ChromaChoice {
    /// 4:4:4 when the Host's serverinfo lists it for the codec and this device's decoder takes it, else 4:2:0.
    #[default]
    Auto,
    /// Always 4:2:0.
    Yuv420,
}

/// The settings that shape a Stream.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `follow-window` (the default) or a fixed `WIDTHxHEIGHT`.
    pub resolution: ResolutionChoice,
    /// Frames a second to ask for: a fixed rate, or the screen's own.
    pub fps: FrameRateChoice,
    /// 0 picks the bitrate from resolution and fps.
    pub bitrate_kbps: u32,
    pub codec: CodecChoice,
    /// The chroma half of the Codec · chroma row.
    pub chroma: ChromaChoice,
    /// Ask Apollo for a virtual display sized to the Stream (ignored by Sunshine): the default for Hosts with
    /// no choice of their own in `virtual_display_hosts`.
    pub virtual_display: bool,
    /// Portrait mode: Follow device, Off or Always (a tall Stream).
    pub portrait: PortraitChoice,
    /// Play the Stream's audio here.
    pub audio: bool,
    /// Look for Hosts announced on the LAN (mDNS).
    pub discover_lan: bool,
    /// Look for Hosts among the Tailscale peers.
    pub discover_tailscale: bool,
    /// Keep the local clipboard's text and an Apollo Host's clipboard the same during a Stream (as far as the
    /// Host's permissions for this Client allow). Sunshine has no clipboard to sync.
    pub clipboard_sync: bool,
    /// Scaling mode: how the picture is sized when it does not match the window.
    pub scaling: ScalingChoice,
    /// Virtual display per Host: a Host's `uniqueid` to on or off. A Host not here takes `virtual_display`.
    pub virtual_display_hosts: BTreeMap<String, bool>,
    /// The app to stream per Host: a Host's `uniqueid` to the app's title. A Host not here streams Desktop
    /// ([`crate::app_choice`]).
    pub app_hosts: BTreeMap<String, String>,
    /// When Input grab turns on by itself: Off, Fullscreen or Always.
    pub input_grab: GrabChoice,
    /// The mouse while Input grab is on: Absolute or Relative.
    pub grab_mouse: MouseChoice,
    /// What the Command key is to the Host: Super or Ctrl. Only a Mac, iPad or iPhone uses it.
    pub command_key: CommandChoice,
    /// What a touch screen does in a Stream.
    pub touch: TouchChoice,
    /// The Key combo prefix; `None` takes `input.toml`'s (Ctrl+Alt+Shift unless changed there).
    pub combo_prefix: Option<PrefixChoice>,
    /// The person's own Host key combos, in the order they are shown.
    pub host_combos: Vec<HostCombo>,
}

impl Settings {
    /// Whether to ask the Host with this `uniqueid` for a Virtual display: its own choice, else the default.
    pub fn virtual_display_for(&self, unique_id: &str) -> bool {
        self.virtual_display_hosts
            .get(unique_id)
            .copied()
            .unwrap_or(self.virtual_display)
    }

    /// Sets the Host's own Virtual display choice; `None` makes it follow the default again.
    pub fn set_virtual_display_for(&mut self, unique_id: &str, on: Option<bool>) {
        match on {
            Some(on) => {
                self.virtual_display_hosts.insert(unique_id.to_string(), on);
            }
            None => {
                self.virtual_display_hosts.remove(unique_id);
            }
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            resolution: ResolutionChoice::FollowWindow,
            fps: FrameRateChoice::default(),
            bitrate_kbps: 0,
            codec: CodecChoice::Auto,
            chroma: ChromaChoice::Auto,
            virtual_display: true,
            portrait: PortraitChoice::default(),
            audio: true,
            discover_lan: true,
            discover_tailscale: true,
            clipboard_sync: true,
            scaling: ScalingChoice::default(),
            virtual_display_hosts: BTreeMap::new(),
            app_hosts: BTreeMap::new(),
            input_grab: GrabChoice::default(),
            grab_mouse: MouseChoice::default(),
            command_key: CommandChoice::default(),
            touch: TouchChoice::default(),
            combo_prefix: None,
            host_combos: Vec::new(),
        }
    }
}

/// A Host the person added or paired with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SavedHost {
    /// The name to show (the Host's hostname unless the person renamed it).
    pub name: String,
    /// The Host's `uniqueid`; empty for an address added by hand that never answered yet.
    #[serde(default)]
    pub unique_id: String,
    /// Addresses to try, most preferred first: `host`, `host:port` or `[v6]:port`.
    pub addresses: Vec<String>,
    /// True once pairing finished and the Host certificate is saved.
    #[serde(default)]
    pub paired: bool,
    /// The Host's MAC address for Wake (`16:00:18:77:44:06`), learnt from its HTTPS serverinfo while it was
    /// online and paired; `None` until then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac: Option<String>,
}

/// Everything in `lumen.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AppConfig {
    /// The `uniqueid` this Client sends; made once and kept.
    pub client_id: String,
    pub settings: Settings,
    pub hosts: Vec<SavedHost>,
    /// The one-time hint that names the Key combo prefix was shown at a first Stream (option A of docs/ux.md).
    pub prefix_hint_shown: bool,
    /// The `uniqueid`s of saved Hosts that no longer know this Client (they answered 401), until it pairs again.
    pub forgot_us: BTreeSet<String>,
}

impl AppConfig {
    /// True the first time it is asked, when the hint naming the Key combo prefix should show; it marks the
    /// hint shown, so every later call is false. Save the config afterwards to remember it.
    pub fn take_prefix_hint(&mut self) -> bool {
        !std::mem::replace(&mut self.prefix_hint_shown, true)
    }

    /// The saved Host with this `uniqueid`.
    pub fn host(&self, unique_id: &str) -> Option<&SavedHost> {
        self.hosts
            .iter()
            .find(|h| !h.unique_id.is_empty() && h.unique_id == unique_id)
    }

    /// Adds `host`, or merges it into the saved Host with the same `uniqueid` (or, for one with no
    /// `uniqueid` yet, the same first address): new addresses go after the known ones, and the name, pairing
    /// and `uniqueid` take the new values when given. Returns the index of the entry.
    pub fn upsert_host(&mut self, host: SavedHost) -> usize {
        if host.paired {
            self.forgot_us.remove(&host.unique_id);
        }
        let existing = self.hosts.iter().position(|h| {
            (!host.unique_id.is_empty() && h.unique_id == host.unique_id)
                || (host.addresses.iter().any(|a| h.addresses.contains(a))
                    && (h.unique_id.is_empty() || host.unique_id.is_empty()))
        });
        match existing {
            Some(i) => {
                let saved = &mut self.hosts[i];
                if !host.unique_id.is_empty() {
                    saved.unique_id = host.unique_id;
                }
                if !host.name.is_empty() {
                    saved.name = host.name;
                }
                saved.paired |= host.paired;
                if host.mac.is_some() {
                    saved.mac = host.mac;
                }
                for address in host.addresses {
                    if !saved.addresses.contains(&address) {
                        saved.addresses.push(address);
                    }
                }
                i
            }
            None => {
                self.hosts.push(host);
                self.hosts.len() - 1
            }
        }
    }

    /// What discovery learned about a Host: it answered with this `uniqueid` and `name` on these `addresses`
    /// (`host:port`). Every saved entry with that `uniqueid`, or with none yet and one of those addresses, takes
    /// both, and entries that turn out to be one Host merge into the first (B27: a Host added by one typed
    /// address and paired by another was saved twice). Saves no new address. True when the saved Hosts changed.
    pub fn learn_host(&mut self, unique_id: &str, name: &str, addresses: &[String]) -> bool {
        if unique_id.is_empty() {
            return false;
        }
        let before = self.hosts.clone();
        for h in &mut self.hosts {
            let same = h.unique_id == unique_id
                || (h.unique_id.is_empty() && h.addresses.iter().any(|a| addresses.contains(a)));
            if same {
                h.unique_id = unique_id.to_string();
                if !name.is_empty() {
                    h.name = name.to_string();
                }
            }
        }
        if let Some(first) = self.hosts.iter().position(|h| h.unique_id == unique_id) {
            let mut i = first + 1;
            while i < self.hosts.len() {
                if self.hosts[i].unique_id != unique_id {
                    i += 1;
                    continue;
                }
                let other = self.hosts.remove(i);
                let into = &mut self.hosts[first];
                into.paired |= other.paired;
                if into.mac.is_none() {
                    into.mac = other.mac;
                }
                for a in other.addresses {
                    if !into.addresses.contains(&a) {
                        into.addresses.push(a);
                    }
                }
            }
        }
        self.hosts != before
    }

    /// Saves the MAC address the Host with this `uniqueid` gave in its HTTPS serverinfo, for Wake. A missing
    /// or unreadable MAC (all zeroes, as over plain HTTP) keeps the one saved before. True when the saved
    /// Host changed (save the config then).
    pub fn remember_mac(&mut self, unique_id: &str, mac: Option<&str>) -> bool {
        let Some(mac) = mac.and_then(|m| m.parse::<lumen_proto::wake::MacAddress>().ok()) else {
            return false;
        };
        let mac = mac.to_string();
        match self
            .hosts
            .iter_mut()
            .find(|h| !h.unique_id.is_empty() && h.unique_id == unique_id)
        {
            Some(h) if h.mac.as_deref() != Some(mac.as_str()) => {
                h.mac = Some(mac);
                true
            }
            _ => false,
        }
    }

    /// The Host with this `uniqueid` no longer knows this Client: it is saved as not paired until it is paired
    /// again. True when the saved Hosts changed (save the config then).
    pub fn host_forgot_us(&mut self, unique_id: &str) -> bool {
        let mut changed = false;
        for h in &mut self.hosts {
            if h.paired && !h.unique_id.is_empty() && h.unique_id == unique_id {
                h.paired = false;
                changed = true;
            }
        }
        if changed {
            self.forgot_us.insert(unique_id.to_string());
        }
        changed
    }

    /// Removes the Host with this `uniqueid`; true when one was there.
    pub fn remove_host(&mut self, unique_id: &str) -> bool {
        self.forgot_us.remove(unique_id);
        let before = self.hosts.len();
        self.hosts.retain(|h| h.unique_id != unique_id);
        before != self.hosts.len()
    }

    /// Parses `lumen.toml` text.
    pub fn from_toml(text: &str) -> Result<AppConfig, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    /// The `lumen.toml` text.
    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).expect("AppConfig always serializes")
    }
}

/// The config dir and the files in it.
#[derive(Clone, Debug)]
pub struct ConfigStore {
    root: PathBuf,
}

impl ConfigStore {
    /// The platform config dir (`~/.config/lumen` on Linux, `%APPDATA%\lumen\config` on Windows,
    /// `~/Library/Application Support/lumen` on macOS).
    pub fn platform() -> Result<ConfigStore, ConfigError> {
        let dirs =
            directories::ProjectDirs::from("", "", "lumen").ok_or(ConfigError::NoConfigDir)?;
        Ok(ConfigStore::at(dirs.config_dir()))
    }

    /// A store rooted at `root` (tests, or a `--config` override).
    pub fn at(root: impl Into<PathBuf>) -> ConfigStore {
        ConfigStore { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn config_path(&self) -> PathBuf {
        self.root.join(CONFIG_FILE)
    }

    pub fn identity_dir(&self) -> PathBuf {
        self.root.join(IDENTITY_DIR)
    }

    pub fn input_path(&self) -> PathBuf {
        self.root.join(INPUT_FILE)
    }

    /// Where the certificate of the Host with this `uniqueid` is kept. The id is reduced to safe characters so
    /// a Host cannot name a path outside the dir.
    pub fn host_cert_path(&self, unique_id: &str) -> PathBuf {
        let safe: String = unique_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.root.join(HOSTS_DIR).join(format!("{safe}.der"))
    }

    /// Reads `lumen.toml`; a missing file gives the defaults. A config with no `client_id` gets a new one
    /// (saved by the next [`ConfigStore::save`]).
    pub fn load(&self) -> Result<AppConfig, ConfigError> {
        let path = self.config_path();
        let mut config = match std::fs::read_to_string(&path) {
            Ok(text) => AppConfig::from_toml(&text)
                .map_err(|message| ConfigError::Parse { path, message })?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => AppConfig::default(),
            Err(source) => return Err(ConfigError::Io { path, source }),
        };
        if lumen_proto::UniqueId::parse(&config.client_id).is_none() {
            config.client_id = lumen_proto::UniqueId::random().as_str().to_string();
        }
        Ok(config)
    }

    /// Writes `lumen.toml` (through a temporary file, so a crash never leaves half a file).
    pub fn save(&self, config: &AppConfig) -> Result<(), ConfigError> {
        let io_err = |path: &Path| {
            let path = path.to_path_buf();
            move |source| ConfigError::Io { path, source }
        };
        std::fs::create_dir_all(&self.root).map_err(io_err(&self.root))?;
        let path = self.config_path();
        let tmp = self.root.join(format!("{CONFIG_FILE}.tmp"));
        std::fs::write(&tmp, config.to_toml()).map_err(io_err(&tmp))?;
        std::fs::rename(&tmp, &path).map_err(io_err(&path))
    }

    /// The saved certificate of a paired Host.
    pub fn load_host_cert(&self, unique_id: &str) -> Result<Vec<u8>, ConfigError> {
        let path = self.host_cert_path(unique_id);
        std::fs::read(&path).map_err(|source| ConfigError::Io { path, source })
    }

    /// Saves a paired Host's certificate.
    pub fn save_host_cert(&self, unique_id: &str, der: &[u8]) -> Result<(), ConfigError> {
        let path = self.host_cert_path(unique_id);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|source| ConfigError::Io {
                path: dir.to_path_buf(),
                source,
            })?;
        }
        lumen_crypto::private_file::write_private(&path, der)
            .map_err(|source| ConfigError::Io { path, source })
    }

    /// Forgets a Host's certificate (after unpairing); a missing file is fine.
    pub fn remove_host_cert(&self, unique_id: &str) -> Result<(), ConfigError> {
        let path = self.host_cert_path(unique_id);
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(source) => Err(ConfigError::Io { path, source }),
        }
    }

    /// The Client identity, made and saved on first use.
    pub fn identity(&self) -> Result<lumen_crypto::ClientIdentity, ConfigError> {
        lumen_crypto::ClientIdentity::load_or_generate(&self.identity_dir())
            .map_err(|e| ConfigError::Crypto(e.to_string()))
    }

    /// True when the client certificate and key are made already, so [`ConfigStore::identity`] is quick.
    pub fn has_identity(&self) -> bool {
        lumen_crypto::ClientIdentity::is_stored(&self.identity_dir())
    }

    /// lumen-input's key combo bindings; a missing file gives the defaults.
    pub fn input_config(&self) -> Result<lumen_input::InputConfig, ConfigError> {
        let path = self.input_path();
        lumen_input::InputConfig::load(&path).map_err(|e| ConfigError::Parse {
            path,
            message: e.to_string(),
        })
    }
}
