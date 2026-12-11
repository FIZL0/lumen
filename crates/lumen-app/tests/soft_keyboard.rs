//! The soft-keyboard bridge's queue and show/hide hook. One test, because the bridge is process-wide state
//! and tests in one binary run in parallel.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

use lumen_app::soft_keyboard::{self, SoftKey};

static SHOWN: AtomicU8 = AtomicU8::new(0);

extern "C" fn hook(show: bool) {
    SHOWN.store(if show { 2 } else { 1 }, Ordering::SeqCst);
}

#[test]
fn queue_waker_and_visibility_hook() {
    // No hook yet: the shell learns the platform cannot show a keyboard.
    assert!(!soft_keyboard::set_visible(true));

    soft_keyboard::set_visibility_hook(Some(hook));
    assert!(soft_keyboard::set_visible(true));
    assert_eq!(SHOWN.load(Ordering::SeqCst), 2);
    assert!(soft_keyboard::set_visible(false));
    assert_eq!(SHOWN.load(Ordering::SeqCst), 1);
    soft_keyboard::set_visibility_hook(None);
    assert!(!soft_keyboard::set_visible(true));

    let wakes = Arc::new(AtomicUsize::new(0));
    let w = wakes.clone();
    soft_keyboard::set_waker(move || {
        w.fetch_add(1, Ordering::SeqCst);
    });

    assert!(soft_keyboard::drain().is_empty());
    soft_keyboard::push(SoftKey::Text("hé".into()));
    soft_keyboard::push(SoftKey::Text(String::new())); // dropped: nothing typed
    soft_keyboard::push(SoftKey::Backspace);
    soft_keyboard::push(SoftKey::Text("\n".into()));
    assert_eq!(wakes.load(Ordering::SeqCst), 3);
    assert_eq!(
        soft_keyboard::drain(),
        vec![
            SoftKey::Text("hé".into()),
            SoftKey::Backspace,
            SoftKey::Text("\n".into())
        ]
    );
    assert!(soft_keyboard::drain().is_empty());
}
