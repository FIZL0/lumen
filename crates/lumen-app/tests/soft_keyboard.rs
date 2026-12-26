//! The soft-keyboard bridge: its queue, show/hide hook and reported height in one test, because they are
//! process-wide state and tests in one binary run in parallel; and the height's slide by itself.

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use lumen_app::soft_keyboard::{self, Curve, HeightSlide, SoftKey, clear_height};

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

    // A new height wakes the shell once; the same one again is no news.
    assert!(!soft_keyboard::take_height_changed());
    soft_keyboard::report_height(336.0, Duration::ZERO, Curve::LINEAR);
    soft_keyboard::report_height(336.0, Duration::ZERO, Curve::LINEAR);
    assert_eq!(wakes.load(Ordering::SeqCst), 4);
    assert!(soft_keyboard::take_height_changed());
    assert!(!soft_keyboard::take_height_changed());
    assert_eq!(soft_keyboard::height(Instant::now()), (336.0, false));
}

static HARDWARE_CALLS: Mutex<Vec<bool>> = Mutex::new(Vec::new());

extern "C" fn hardware_hook(wanted: bool) {
    HARDWARE_CALLS.lock().unwrap().push(wanted);
}

#[test]
fn the_platform_hears_once_when_a_stream_wants_hardware_keys_and_once_when_not() {
    soft_keyboard::set_hardware_keys_hook(Some(hardware_hook));
    // Asked every turn of the event loop: before, during and after a Stream.
    for wanted in [false, false, true, true, true, false, false] {
        soft_keyboard::want_hardware_keys(wanted);
    }
    soft_keyboard::set_hardware_keys_hook(None);
    soft_keyboard::want_hardware_keys(true);
    assert_eq!(*HARDWARE_CALLS.lock().unwrap(), [true, false]);
}

#[test]
fn the_height_slides_from_where_it_is_and_stays() {
    let mut h = HeightSlide::HIDDEN;
    let t = Instant::now();
    let ms = Duration::from_millis;
    assert_eq!(h.at(t), (0.0, false));
    assert!(h.go(336.0, ms(200), Curve::LINEAR, t));
    assert_eq!(h.at(t), (0.0, true));
    let (half, moving) = h.at(t + ms(100));
    assert!((half - 168.0).abs() < 0.5 && moving, "{half}");
    assert_eq!(h.at(t + ms(200)), (336.0, false));
    // The same height again (Android is asked every turn) does not start the slide over.
    assert!(!h.go(336.0, ms(200), Curve::LINEAR, t + ms(50)));
    assert!((h.at(t + ms(100)).0 - 168.0).abs() < 0.5);
    // Turned round halfway up: down from there, with no jump.
    assert!(h.go(0.0, ms(200), Curve::LINEAR, t + ms(100)));
    assert!((h.at(t + ms(100)).0 - 168.0).abs() < 0.5);
    assert!((h.at(t + ms(200)).0 - 84.0).abs() < 0.5);
    assert_eq!(h.at(t + ms(300)), (0.0, false));
    // No time at all (the phone turned): there at once. Nonsense is no keyboard.
    assert!(h.go(291.0, Duration::ZERO, Curve::LINEAR, t + ms(300)));
    assert_eq!(h.at(t + ms(300)), (291.0, false));
    assert!(h.go(-5.0, Duration::ZERO, Curve::LINEAR, t + ms(300)));
    assert_eq!(h.at(t + ms(300)), (0.0, false));
}

#[test]
fn every_curve_starts_at_0_ends_at_1_and_never_goes_back() {
    let ios = (0..=3).chain([7]).map(Curve::from_ios);
    for curve in ios.chain([Curve::ANDROID_SHOW, Curve::ANDROID_HIDE]) {
        assert_eq!((curve.at(0.0), curve.at(1.0)), (0.0, 1.0));
        let mut last = 0.0;
        for i in 1..=100 {
            let at = curve.at(i as f32 / 100.0);
            assert!(
                (last - 0.001..=1.001).contains(&at),
                "{curve:?} at {i}: {at}"
            );
            last = at;
        }
    }
    assert!((Curve::LINEAR.at(0.3) - 0.3).abs() < 0.001);
    assert!(Curve::from_ios(7).at(0.3) > 0.6, "the keyboard starts fast");
}

#[test]
fn a_keyboard_off_the_bottom_lifts_the_toolbar_only_when_it_would_cover_it() {
    // Docked, and an iPad's split keyboard just above the bottom edge.
    assert_eq!(clear_height(320.0, 0.0), 320.0);
    assert_eq!(clear_height(347.0, 11.0), 347.0);
    // Dragged up a little: part of the toolbar or the More keys row would still be under it.
    assert_eq!(clear_height(400.0, 80.0), 400.0);
    // Dragged up the screen: both rows and the home indicator fit below it.
    assert_eq!(clear_height(449.0, 113.0), 0.0);
    // Hidden or floating.
    assert_eq!(clear_height(0.0, 0.0), 0.0);
}
