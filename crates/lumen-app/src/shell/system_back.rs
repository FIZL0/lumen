//! Android's system Back (the Back button, or the back swipe of gesture navigation) during a Stream: it opens the
//! Edge menu, and Back again closes it. The back swipe can take the left-edge swipe that opens the menu, so without
//! this there could be no way to End the Stream.

use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey, PhysicalKey};

/// Whether a key is the system Back. winit gives it as the browser's Back key with no physical key code; a real
/// keyboard's browser Back key has one, and stays a key for the Host.
pub fn is_system_back(physical: PhysicalKey, logical: &Key) -> bool {
    matches!(physical, PhysicalKey::Unidentified(_))
        && *logical == Key::Named(NamedKey::BrowserBack)
}

/// What is open over the Stream when Back is pressed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Open {
    pub edge_menu: bool,
    /// The End confirm, over the Edge menu.
    pub end_confirm: bool,
    /// A Host command's question, in the Edge menu.
    pub question: bool,
    /// The person already left the Stream: it is ending.
    pub leaving: bool,
}

/// What Back does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackStep {
    OpenEdgeMenu,
    CloseEdgeMenu,
    /// As the End confirm's Cancel: back to the Stream.
    CancelEnd,
    /// As the question's Cancel: back to the Edge menu.
    CancelQuestion,
}

/// What a press or release of Back does: only a first press does anything, not its release or a held Back's repeats.
pub fn step(state: ElementState, repeat: bool, open: Open) -> Option<BackStep> {
    if state != ElementState::Pressed || repeat || open.leaving {
        return None;
    }
    Some(match open {
        Open {
            edge_menu: false, ..
        } => BackStep::OpenEdgeMenu,
        Open {
            end_confirm: true, ..
        } => BackStep::CancelEnd,
        Open { question: true, .. } => BackStep::CancelQuestion,
        _ => BackStep::CloseEdgeMenu,
    })
}
