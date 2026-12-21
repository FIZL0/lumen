//! The Frame rate setting: a fixed rate, or the refresh rate of the screen lumen is on.
//!
//! The rate is read when a Stream is set up, so a window moved to another screen takes that screen's rate at
//! the next set-up (a new Stream, or the same one after a resize).

/// The rate asked for when the screen does not say its own, and the default choice.
pub const DEFAULT_FPS: u32 = 60;

/// The Frame rate setting. Saved in `lumen.toml` as `fps = 60`, or `fps = "match-screen"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameRateChoice {
    /// The refresh rate of the screen lumen's window is on.
    MatchScreen,
    /// This many frames a second.
    Fixed(u32),
}

/// The name [`FrameRateChoice::MatchScreen`] is saved under.
const MATCH_SCREEN: &str = "match-screen";

impl FrameRateChoice {
    /// The choices the settings show. Android has no [`FrameRateChoice::MatchScreen`]: winit cannot read its
    /// screen's refresh rate.
    pub const SHOWN: &[FrameRateChoice] = &[
        #[cfg(not(target_os = "android"))]
        FrameRateChoice::MatchScreen,
        FrameRateChoice::Fixed(30),
        FrameRateChoice::Fixed(60),
        FrameRateChoice::Fixed(120),
    ];

    /// The words the settings show.
    pub fn label(self) -> String {
        match self {
            FrameRateChoice::MatchScreen => "Match this screen".to_string(),
            FrameRateChoice::Fixed(fps) => fps.to_string(),
        }
    }

    /// The frames a second to ask the Host for, on a screen that refreshes `screen_millihertz` thousandths of
    /// a time a second (`None` when the platform does not say). Screens rarely run at a whole rate (59.94 or
    /// 143.86 Hz), and the protocol takes whole ones: the nearest is asked.
    pub fn fps(self, screen_millihertz: Option<u32>) -> u32 {
        match self {
            FrameRateChoice::Fixed(fps) => fps,
            FrameRateChoice::MatchScreen => screen_millihertz
                .map(|mhz| mhz.saturating_add(500) / 1000)
                .filter(|&fps| fps > 0)
                .unwrap_or(DEFAULT_FPS),
        }
    }
}

impl Default for FrameRateChoice {
    fn default() -> Self {
        FrameRateChoice::Fixed(DEFAULT_FPS)
    }
}

impl serde::Serialize for FrameRateChoice {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            FrameRateChoice::MatchScreen => s.serialize_str(MATCH_SCREEN),
            FrameRateChoice::Fixed(fps) => s.serialize_u32(*fps),
        }
    }
}

impl<'de> serde::Deserialize<'de> for FrameRateChoice {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Saved {
            Fps(u32),
            Name(String),
        }
        match Saved::deserialize(d)? {
            Saved::Fps(fps) => Ok(FrameRateChoice::Fixed(fps)),
            Saved::Name(name) if name == MATCH_SCREEN => Ok(FrameRateChoice::MatchScreen),
            Saved::Name(name) => Err(serde::de::Error::custom(format!(
                "fps must be a number or {MATCH_SCREEN:?}, not {name:?}"
            ))),
        }
    }
}
