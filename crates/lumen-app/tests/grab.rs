//! The system-key grab's state machine, driven with a fake backend.

use std::cell::RefCell;
use std::rc::Rc;

use lumen_app::grab::{
    CapturedKey, GrabBackend, GrabError, GrabStatus, HookFilter, HookVerdict, NoGrab, SystemKeyGrab,
};
use winit::keyboard::KeyCode;

/// What the fake backend was asked to do, and what it answers.
#[derive(Default)]
struct Log {
    grabs: u32,
    releases: u32,
    holding: bool,
    refuse: Option<GrabError>,
    captured: Vec<CapturedKey>,
}

#[derive(Clone, Default)]
struct Fake(Rc<RefCell<Log>>);

impl GrabBackend for Fake {
    fn name(&self) -> &'static str {
        "fake"
    }
    fn grab(&mut self) -> Result<(), GrabError> {
        let mut log = self.0.borrow_mut();
        assert!(!log.holding, "grab while already grabbed");
        log.grabs += 1;
        if let Some(e) = log.refuse.clone() {
            return Err(e);
        }
        log.holding = true;
        Ok(())
    }
    fn release(&mut self) {
        let mut log = self.0.borrow_mut();
        assert!(log.holding, "release while not grabbed");
        log.releases += 1;
        log.holding = false;
    }
    fn take_captured(&mut self) -> Vec<CapturedKey> {
        std::mem::take(&mut self.0.borrow_mut().captured)
    }
}

fn setup() -> (SystemKeyGrab<Fake>, Rc<RefCell<Log>>) {
    let fake = Fake::default();
    let log = fake.0.clone();
    (SystemKeyGrab::new(fake), log)
}

#[test]
fn starts_off_and_grabs_when_wanted() {
    let (mut g, log) = setup();
    assert_eq!(g.status(), GrabStatus::Off);
    assert!(g.set_wanted(true).is_empty());
    assert_eq!(g.status(), GrabStatus::Active);
    assert!(log.borrow().holding);
    // Asking again grabs nothing twice.
    assert!(g.set_wanted(true).is_empty());
    assert_eq!(log.borrow().grabs, 1);
}

#[test]
fn turning_grab_off_lifts_every_held_key() {
    let (mut g, log) = setup();
    g.set_wanted(true);
    g.key(KeyCode::SuperLeft, true);
    g.key(KeyCode::AltLeft, true);
    g.key(KeyCode::Tab, true);
    g.key(KeyCode::Tab, false);
    let mut ups = g.set_wanted(false);
    ups.sort();
    let mut expected = vec![KeyCode::SuperLeft, KeyCode::AltLeft];
    expected.sort();
    assert_eq!(ups, expected);
    assert_eq!(g.status(), GrabStatus::Off);
    assert!(!log.borrow().holding);
    assert_eq!(log.borrow().releases, 1);
    // Nothing is left to lift a second time.
    assert!(g.set_wanted(false).is_empty());
    assert_eq!(g.held().count(), 0);
}

#[test]
fn focus_loss_releases_and_lifts_keys_then_focus_brings_it_back() {
    let (mut g, log) = setup();
    g.set_wanted(true);
    g.key(KeyCode::ControlLeft, true);
    g.key(KeyCode::Escape, true);
    let mut ups = g.focus_changed(false);
    ups.sort();
    assert_eq!(ups, vec![KeyCode::ControlLeft, KeyCode::Escape]);
    assert_eq!(g.status(), GrabStatus::Suspended);
    assert!(!log.borrow().holding);
    // Focus back while still wanted: the grab comes back, with nothing held.
    assert!(g.focus_changed(true).is_empty());
    assert_eq!(g.status(), GrabStatus::Active);
    assert_eq!(log.borrow().grabs, 2);
    assert_eq!(g.held().count(), 0);
}

#[test]
fn wanting_grab_without_focus_waits_for_focus() {
    let (mut g, log) = setup();
    g.focus_changed(false);
    g.set_wanted(true);
    assert_eq!(g.status(), GrabStatus::Suspended);
    assert_eq!(log.borrow().grabs, 0);
    g.focus_changed(true);
    assert_eq!(g.status(), GrabStatus::Active);
}

#[test]
fn keys_pressed_before_the_grab_are_not_lifted_by_it() {
    let (mut g, _log) = setup();
    g.key(KeyCode::KeyA, true);
    g.set_wanted(true);
    g.key(KeyCode::KeyB, true);
    assert_eq!(g.set_wanted(false), vec![KeyCode::KeyB]);
}

#[test]
fn a_key_released_while_grabbed_is_not_lifted_again() {
    let (mut g, _log) = setup();
    g.set_wanted(true);
    g.key(KeyCode::SuperLeft, true);
    g.key(KeyCode::SuperLeft, true); // key-repeat
    g.key(KeyCode::SuperLeft, false);
    assert!(g.set_wanted(false).is_empty());
}

#[test]
fn a_refused_grab_reports_failure_and_still_lifts_keys() {
    let (mut g, log) = setup();
    log.borrow_mut().refuse = Some(GrabError::NeedsPermission("Accessibility".into()));
    g.set_wanted(true);
    assert_eq!(
        g.status(),
        GrabStatus::Failed(GrabError::NeedsPermission("Accessibility".into()))
    );
    assert!(!g.is_active());
    g.key(KeyCode::KeyQ, true);
    // Turning grab off releases nothing in the backend (it never held) but still lifts the key.
    assert_eq!(g.set_wanted(false), vec![KeyCode::KeyQ]);
    assert_eq!(log.borrow().releases, 0);
    assert_eq!(g.status(), GrabStatus::Off);
    // Permission given: the next try grabs.
    log.borrow_mut().refuse = None;
    g.set_wanted(true);
    assert_eq!(g.status(), GrabStatus::Active);
    assert_eq!(log.borrow().grabs, 2);
}

#[test]
fn captured_keys_are_handed_over_and_counted_as_held() {
    let (mut g, log) = setup();
    g.set_wanted(true);
    log.borrow_mut().captured = vec![
        CapturedKey {
            code: KeyCode::SuperLeft,
            pressed: true,
        },
        CapturedKey {
            code: KeyCode::KeyD,
            pressed: true,
        },
        CapturedKey {
            code: KeyCode::KeyD,
            pressed: false,
        },
    ];
    let keys = g.take_captured();
    assert_eq!(keys.len(), 3);
    assert!(g.take_captured().is_empty());
    assert_eq!(g.held().collect::<Vec<_>>(), vec![KeyCode::SuperLeft]);
    assert_eq!(g.set_wanted(false), vec![KeyCode::SuperLeft]);
}

#[test]
fn dropping_an_active_grab_releases_the_backend() {
    let (mut g, log) = setup();
    g.set_wanted(true);
    drop(g);
    assert!(!log.borrow().holding);
    assert_eq!(log.borrow().releases, 1);
}

#[test]
fn no_grab_backend_reports_unsupported() {
    let mut g = SystemKeyGrab::new(NoGrab { reason: "phone" });
    g.set_wanted(true);
    assert!(matches!(
        g.status(),
        GrabStatus::Failed(GrabError::Unsupported(_))
    ));
    assert!(g.set_wanted(false).is_empty());
}

#[test]
fn hook_filter_takes_presses_and_only_their_releases() {
    let mut f = HookFilter::default();
    // A key held from before the grab: its release goes through the system.
    assert_eq!(f.key(0x1D, false), HookVerdict::PassThrough);
    assert_eq!(f.key(0x5B, true), HookVerdict::Capture);
    assert_eq!(f.key(0x5B, true), HookVerdict::Capture); // key-repeat
    assert_eq!(f.key(0x5B, false), HookVerdict::Capture);
    assert_eq!(f.key(0x5B, false), HookVerdict::PassThrough);
    f.key(0x0F, true);
    f.clear();
    assert_eq!(f.key(0x0F, false), HookVerdict::PassThrough);
}
