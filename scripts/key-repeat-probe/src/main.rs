//! Real key repeat through winit into lumen-input's Key combo engine, the way lumen-app's `stream_key` does it:
//! winit's physical key code -> lumen-app's key map (`shell/keys.rs`, included below) -> `ComboEngine::key`
//! with the default Bindings, a press (repeat or not) as a key-down and a release as a key-up.
//!
//! It opens one window, prints every winit key event and the engine's outputs, and once Left Ctrl is
//! released (the last key of the check's sequence) or the time limit passes, it checks what it saw:
//! - a held A repeated (winit sent repeats) and every press and the release reached the Host;
//! - Ctrl+Alt+Shift+X, with X held long enough to repeat, ran ToggleFullscreen once and sent X to the Host never;
//! - the Host is balanced: the last event it got for every key is a key-up.
//!
//! It ends with a line `RESULT PASS` or `RESULT FAIL: <why>`, and exits 0 or 1 to match.
//! Usage: key-repeat-probe [SECONDS]   (the time limit, 20 by default)

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use lumen_input::{Action, Bindings, ComboEngine, Key, KeyEvent, Output};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

#[allow(dead_code)]
#[path = "../../../crates/lumen-app/src/shell/keys.rs"]
mod keys;

use keys::MappedKey;

/// What winit sent for one key code.
#[derive(Default, Debug)]
struct Seen {
    presses: u32,
    repeats: u32,
    releases: u32,
}

struct Probe {
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    engine: ComboEngine,
    start: Instant,
    limit: Duration,
    winit: BTreeMap<String, Seen>,
    host: Vec<KeyEvent>,
    actions: Vec<Action>,
    finished: bool,
    timed_out: bool,
}

impl Probe {
    fn key(&mut self, code: KeyCode, pressed: bool) {
        let t = self.start.elapsed().as_millis();
        match keys::map(code) {
            Some(MappedKey::Engine(key)) => {
                let event = if pressed {
                    KeyEvent::down(key)
                } else {
                    KeyEvent::up(key)
                };
                for output in self.engine.key(event) {
                    match output {
                        Output::Host(e) => {
                            println!(
                                "{t:6}   HOST {:?} {}",
                                e.key,
                                if e.pressed { "down" } else { "up" }
                            );
                            self.host.push(e);
                        }
                        Output::Action(a) => {
                            println!("{t:6}   ACTION {a:?}");
                            self.actions.push(a);
                        }
                    }
                }
            }
            // lumen-app sends these straight to the Host; the check's sequence uses none.
            Some(MappedKey::Direct(key)) => println!("{t:6}   DIRECT {key:?}"),
            None => println!("{t:6}   UNMAPPED"),
        }
    }

    /// Why the run fails, or nothing when it passes.
    fn verdict(&self) -> Vec<String> {
        let mut why = Vec::new();
        if self.timed_out {
            why.push("timed out before Left Ctrl was released".into());
        }
        let seen = |code: &str| self.winit.get(code);
        let host_count = |key: Key, pressed: bool| {
            self.host
                .iter()
                .filter(|e| e.key == key && e.pressed == pressed)
                .count() as u32
        };

        // A held letter repeats to the Host.
        match seen("KeyA") {
            None => why.push("winit sent nothing for A".into()),
            Some(a) => {
                if a.repeats < 2 {
                    why.push(format!(
                        "A repeated {} times in winit (expected 2 or more)",
                        a.repeats
                    ));
                }
                if host_count(Key::A, true) != a.presses {
                    why.push(format!(
                        "A: {} presses in winit but {} key-downs at the Host",
                        a.presses,
                        host_count(Key::A, true)
                    ));
                }
                if a.releases != 1 || host_count(Key::A, false) != 1 {
                    why.push("A was not released once at the Host".into());
                }
            }
        }

        // A held Key combo runs its action once.
        match seen("KeyX") {
            None => why.push("winit sent nothing for X".into()),
            Some(x) if x.repeats < 2 => why.push(format!(
                "X repeated {} times in winit (expected 2 or more)",
                x.repeats
            )),
            Some(_) => {}
        }
        if self.actions != [Action::ToggleFullscreen] {
            why.push(format!(
                "actions run: {:?} (expected [ToggleFullscreen])",
                self.actions
            ));
        }
        if self.host.iter().any(|e| e.key == Key::X) {
            why.push("X reached the Host".into());
        }

        // The Host ends with nothing held.
        let mut last: BTreeMap<Key, bool> = BTreeMap::new();
        for e in &self.host {
            last.insert(e.key, e.pressed);
        }
        let held: Vec<Key> = last
            .iter()
            .filter(|(_, down)| **down)
            .map(|(k, _)| *k)
            .collect();
        if !held.is_empty() {
            why.push(format!("the Host is left holding {held:?}"));
        }
        why
    }
}

impl ApplicationHandler for Probe {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes().with_title("lumen key-repeat probe");
        let window = Rc::new(el.create_window(attrs).expect("create the window"));
        let context = softbuffer::Context::new(window.clone()).expect("softbuffer context");
        let mut surface =
            softbuffer::Surface::new(&context, window.clone()).expect("softbuffer surface");
        let side = NonZeroU32::new(200).unwrap();
        surface.resize(side, side).expect("size the surface");
        let mut buffer = surface.buffer_mut().expect("surface buffer");
        buffer.fill(0x0033_6699);
        buffer.present().expect("present the surface");
        self.surface = Some(surface);
        self.window = Some(window);
        println!("READY window created");
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let end = self.start + self.limit;
        if self.finished {
            el.exit();
        } else if Instant::now() >= end {
            self.timed_out = true;
            el.exit();
        } else {
            el.set_control_flow(ControlFlow::WaitUntil(end));
        }
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::Focused(f) => println!("FOCUS {f}"),
            WindowEvent::KeyboardInput { event, .. } => {
                let t = self.start.elapsed().as_millis();
                let pressed = event.state == ElementState::Pressed;
                println!(
                    "{t:6} WINIT {:?} pressed={pressed} repeat={}",
                    event.physical_key, event.repeat
                );
                let PhysicalKey::Code(code) = event.physical_key else {
                    return;
                };
                let seen = self.winit.entry(format!("{code:?}")).or_default();
                match (pressed, event.repeat) {
                    (true, false) => seen.presses += 1,
                    (true, true) => {
                        seen.presses += 1;
                        seen.repeats += 1;
                    }
                    (false, _) => seen.releases += 1,
                }
                self.key(code, pressed);
                if code == KeyCode::ControlLeft && !pressed {
                    self.finished = true;
                }
            }
            _ => {}
        }
    }
}

fn main() {
    let secs = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(20);
    let event_loop = EventLoop::new().expect("winit event loop");
    let mut probe = Probe {
        window: None,
        surface: None,
        engine: ComboEngine::new(Bindings::default()),
        start: Instant::now(),
        limit: Duration::from_secs(secs),
        winit: BTreeMap::new(),
        host: Vec::new(),
        actions: Vec::new(),
        finished: false,
        timed_out: false,
    };
    event_loop.run_app(&mut probe).expect("run the event loop");
    for (code, seen) in &probe.winit {
        println!(
            "SUMMARY {code}: {} presses ({} repeats), {} releases",
            seen.presses, seen.repeats, seen.releases
        );
    }
    let why = probe.verdict();
    if why.is_empty() {
        println!("RESULT PASS");
    } else {
        println!("RESULT FAIL: {}", why.join("; "));
        std::process::exit(1);
    }
}
