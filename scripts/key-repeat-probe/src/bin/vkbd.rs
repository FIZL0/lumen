//! A Wayland virtual keyboard (`zwp_virtual_keyboard_v1`) that uploads a given XKB keymap, so with the
//! standard US keymap the evdev codes it sends reach clients unchanged. Only for the headless sway that
//! scripts/key-repeat-check.sh starts: it never runs against a person's desktop.
//!
//! Usage: vkbd KEYMAP_FILE STEP...   where STEP is d:CODE (key down), u:CODE (key up) or s:MS (sleep),
//! CODE an evdev key code (A=30, X=45, Left Ctrl=29, Left Alt=56, Left Shift=42).

use std::fs::File;
use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

/// `wl_keyboard.keymap_format.xkb_v1`.
const XKB_V1: u32 = 1;

#[derive(Default)]
struct Globals {
    seat: Option<wl_seat::WlSeat>,
    manager: Option<ZwpVirtualKeyboardManagerV1>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for Globals {
    fn event(
        g: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name, interface, ..
        } = event
        {
            match interface.as_str() {
                "wl_seat" if g.seat.is_none() => g.seat = Some(registry.bind(name, 1, qh, ())),
                "zwp_virtual_keyboard_manager_v1" => {
                    g.manager = Some(registry.bind(name, 1, qh, ()))
                }
                _ => {}
            }
        }
    }
}

macro_rules! ignore_events {
    ($($t:ty),*) => {$(
        impl Dispatch<$t, ()> for Globals {
            fn event(
                _: &mut Self,
                _: &$t,
                _: <$t as wayland_client::Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }
    )*};
}
ignore_events!(
    wl_seat::WlSeat,
    ZwpVirtualKeyboardManagerV1,
    ZwpVirtualKeyboardV1
);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((keymap_path, steps)) = args.split_first() else {
        eprintln!("usage: vkbd KEYMAP_FILE STEP...");
        std::process::exit(2);
    };
    let conn = Connection::connect_to_env().expect("connect to the Wayland display");
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let _registry = conn.display().get_registry(&qh, ());
    let mut globals = Globals::default();
    queue.roundtrip(&mut globals).expect("Wayland roundtrip");
    let seat = globals.seat.as_ref().expect("the compositor has no seat");
    let manager = globals
        .manager
        .as_ref()
        .expect("the compositor has no zwp_virtual_keyboard_manager_v1");
    let keyboard = manager.create_virtual_keyboard(seat, &qh, ());
    let keymap = File::open(keymap_path).expect("open the keymap file");
    let size = keymap.metadata().expect("keymap file size").len() as u32;
    keyboard.keymap(XKB_V1, keymap.as_fd(), size);
    queue.roundtrip(&mut globals).expect("Wayland roundtrip");
    std::thread::sleep(Duration::from_millis(300));

    let start = Instant::now();
    for step in steps {
        let (kind, value) = step
            .split_once(':')
            .unwrap_or_else(|| panic!("bad step {step}"));
        let value: u32 = value.parse().unwrap_or_else(|_| panic!("bad step {step}"));
        let time = start.elapsed().as_millis() as u32;
        match kind {
            "d" => keyboard.key(time, value, 1),
            "u" => keyboard.key(time, value, 0),
            "s" => std::thread::sleep(Duration::from_millis(value.into())),
            _ => panic!("bad step {step}"),
        }
        conn.flush().expect("flush to the compositor");
    }
    queue.roundtrip(&mut globals).expect("Wayland roundtrip");
    std::thread::sleep(Duration::from_millis(200));
}
