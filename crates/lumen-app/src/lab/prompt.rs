//! The lab panel's prompt box: what the person types is filed as a task through `agent-runner plan add`, with a
//! picture of the app window and the layout and screen it showed.
//!
//! The command runs in lumen's repo: `LUMEN_LAB_REPO` when set, else the checkout this lumen was built from. The
//! runner is `LUMEN_LAB_AGENT_RUNNER` when set, else `agent-runner` on the PATH.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What kind of task the prompt files, with the plan's kind letter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TaskKind {
    /// Something is broken.
    #[default]
    Bug,
    /// New behaviour.
    Feature,
    /// A change to how something looks or works.
    Cleanup,
}

impl TaskKind {
    pub const ALL: [TaskKind; 3] = [TaskKind::Bug, TaskKind::Feature, TaskKind::Cleanup];

    pub fn letter(self) -> &'static str {
        match self {
            TaskKind::Bug => "B",
            TaskKind::Feature => "F",
            TaskKind::Cleanup => "C",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TaskKind::Bug => "Bug",
            TaskKind::Feature => "Feature",
            TaskKind::Cleanup => "Tidy-up",
        }
    }
}

/// One prompt to file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filing {
    pub kind: TaskKind,
    /// What the person typed.
    pub text: String,
    /// "phone" or "desktop".
    pub layout: &'static str,
    /// The screen shown, in words ("Host list", "Stream", …).
    pub screen: String,
    /// The window's size in pixels.
    pub size: (u32, u32),
    /// The picture of the window, when one was taken.
    pub picture: Option<PathBuf>,
}

impl Filing {
    /// The task's text: the person's words, then where in the lab they were.
    pub fn task_text(&self) -> String {
        let mut text = self.text.trim().to_string();
        text.push_str(&format!(
            " (filed from the UI lab, lumen --lab: {} layout, {} screen, window {}x{}",
            self.layout, self.screen, self.size.0, self.size.1
        ));
        match &self.picture {
            Some(p) => text.push_str(&format!("; picture of the screen: {})", p.display())),
            None => text.push(')'),
        }
        text.push_str(". Check: reproduce it in lumen --lab and add an offline test for it.");
        text
    }

    /// The arguments to `agent-runner`.
    pub fn args(&self) -> Vec<String> {
        vec!["plan".into(), "add".into(), self.kind.letter().into(), self.task_text()]
    }
}

/// The repo to file in.
pub fn repo() -> PathBuf {
    match std::env::var_os("LUMEN_LAB_REPO") {
        Some(dir) => PathBuf::from(dir),
        // crates/lumen-app, two levels down.
        None => Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
    }
}

/// The agent-runner command.
pub fn runner() -> PathBuf {
    std::env::var_os("LUMEN_LAB_AGENT_RUNNER")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("agent-runner"))
}

/// Files `filing` and returns what agent-runner said (the new task's id among it), or why it failed.
pub fn file(filing: &Filing) -> Result<String, String> {
    let mut cmd = Command::new(runner());
    // As for the tailscale CLI (lumen-proto's discover.rs): no console window of its own.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    let out = cmd
        .args(filing.args())
        .current_dir(repo())
        .output()
        .map_err(|e| format!("{}: {e}", runner().display()))?;
    let said = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if out.status.success() {
        Ok(said(&out.stdout))
    } else {
        let mut why = said(&out.stderr);
        if why.is_empty() {
            why = said(&out.stdout);
        }
        Err(format!("agent-runner failed ({}): {why}", out.status))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_task_says_where_in_the_lab_it_was_filed() {
        let f = Filing {
            kind: TaskKind::Bug,
            text: "  The PIN is cut off  ".into(),
            layout: "phone",
            screen: "Pairing".into(),
            size: (393, 852),
            picture: Some(PathBuf::from("/tmp/x.png")),
        };
        let args = f.args();
        assert_eq!(&args[..3], ["plan", "add", "B"]);
        assert!(args[3].starts_with("The PIN is cut off (filed from the UI lab"));
        assert!(args[3].contains("phone layout, Pairing screen, window 393x852"));
        assert!(args[3].contains("/tmp/x.png"));
    }
}
