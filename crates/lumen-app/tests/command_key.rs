//! The Command key sends setting (F91): Command is Super to the Host, or Ctrl, so that Command+C copies there.

use lumen_app::config::AppConfig;
use lumen_app::keymap::HostKeyboard;
use lumen_app::more_settings::{CommandChoice, PrefixChoice, with_prefix};
use lumen_app::shell::keys::{self, MappedKey};
use lumen_app::shell::stream_focus::{self, HostMouse};
use lumen_app::soft_keyboard::{self, SoftKey};
use lumen_input::{Action, Bindings, ComboEngine, KeyEvent, Output};
use lumen_proto::input::{InputPacket, Key as HostKey, Modifiers, key_packet};
use winit::keyboard::KeyCode as K;

const DOWN: bool = true;
const UP: bool = false;

/// The keyboard half of a Stream: physical keys in, the Host's packets and lumen's own actions out.
struct Stream {
    engine: ComboEngine,
    keyboard: HostKeyboard,
    actions: Vec<Action>,
}

impl Stream {
    fn new(choice: CommandChoice, grabbed: bool, prefix: Option<PrefixChoice>) -> Stream {
        let mut engine = ComboEngine::new(with_prefix(&Bindings::default(), prefix));
        engine.set_super_sends_ctrl(choice.sends_ctrl());
        engine.set_grabbed(grabbed);
        Stream {
            engine,
            keyboard: HostKeyboard::default(),
            actions: Vec::new(),
        }
    }

    fn outputs(&mut self, outputs: Vec<Output>) -> Vec<InputPacket> {
        let mut packets = Vec::new();
        for output in outputs {
            match output {
                Output::Host(event) => packets.extend(self.keyboard.engine_event(event)),
                Output::Action(action) => self.actions.push(action),
            }
        }
        packets
    }

    fn keys(&mut self, steps: &[(K, bool)]) -> Vec<InputPacket> {
        let mut packets = Vec::new();
        for &(code, pressed) in steps {
            let Some(MappedKey::Engine(key)) = keys::map(code) else {
                panic!("{code:?} is not the engine's");
            };
            let outputs = self.engine.key(KeyEvent { key, pressed });
            packets.extend(self.outputs(outputs));
        }
        packets
    }

    fn holds_nothing(&self) -> bool {
        self.keyboard.modifiers() == Modifiers::NONE && self.engine.host_keys_down().count() == 0
    }
}

const COMMAND_C: [(K, bool); 4] =
    [(K::SuperLeft, DOWN), (K::KeyC, DOWN), (K::KeyC, UP), (K::SuperLeft, UP)];

/// `modifier`+C as the Host gets it.
fn chord(modifier: HostKey, byte: Modifiers) -> Vec<InputPacket> {
    vec![
        key_packet(modifier, DOWN, byte),
        key_packet(HostKey::C, DOWN, byte),
        key_packet(HostKey::C, UP, byte),
        key_packet(modifier, UP, Modifiers::NONE),
    ]
}

#[test]
fn a_computers_command_c_is_ctrl_c_with_or_without_input_grab() {
    for grabbed in [false, true] {
        let mut stream = Stream::new(CommandChoice::Ctrl, grabbed, None);
        assert_eq!(stream.keys(&COMMAND_C), chord(HostKey::LeftCtrl, Modifiers::CTRL));
        assert!(stream.holds_nothing());
    }
}

#[test]
fn by_default_a_computers_command_c_is_super_c() {
    assert_eq!(CommandChoice::default(), CommandChoice::Super);
    let mut stream = Stream::new(CommandChoice::default(), true, None);
    assert_eq!(stream.keys(&COMMAND_C), chord(HostKey::LeftSuper, Modifiers::META));
    assert!(stream.holds_nothing());
    // With no Input grab Command stays local, as before.
    let mut stream = Stream::new(CommandChoice::default(), false, None);
    assert_eq!(stream.keys(&[COMMAND_C[0], COMMAND_C[3]]), []);
}

/// One test for all of it: the hardware keyboard's state is the whole process's.
#[test]
fn a_phones_hardware_command_c_follows_the_setting() {
    const LEFT_COMMAND: u16 = 0xE3;
    const C: u16 = 0x06;
    let steps = [(LEFT_COMMAND, DOWN), (C, DOWN), (C, UP), (LEFT_COMMAND, UP)];
    let press = |steps: &[(u16, bool)]| -> Vec<bool> {
        steps.iter().map(|&(usage, down)| soft_keyboard::hardware_key(usage, down)).collect()
    };
    let queued = || -> Vec<(K, bool)> {
        soft_keyboard::drain()
            .into_iter()
            .map(|key| match key {
                SoftKey::Key { code, pressed } => (code, pressed),
                other => panic!("{other:?} is text"),
            })
            .collect()
    };

    // The default, as before the setting: iOS keeps Command and its shortcuts, so the Host gets no key of them.
    soft_keyboard::want_hardware_keys(true);
    assert!(!soft_keyboard::takes_command());
    assert_eq!(press(&steps), [false; 4]);
    assert_eq!(queued(), []);

    soft_keyboard::set_command_sends_ctrl(true);
    assert!(soft_keyboard::takes_command());
    // The C is taken, so the text field does not type it as well.
    assert_eq!(press(&steps), [false, true, true, false]);
    let mut stream = Stream::new(CommandChoice::Ctrl, false, None);
    assert_eq!(stream.keys(&queued()), chord(HostKey::LeftCtrl, Modifiers::CTRL));
    assert!(stream.holds_nothing());

    // iOS never tells of the C's release: letting go of Command lifts it.
    press(&[steps[0], steps[1], steps[3]]);
    assert_eq!(stream.keys(&queued()), chord(HostKey::LeftCtrl, Modifiers::CTRL));

    // The focus goes with both held, and the setting stays.
    press(&steps[..2]);
    soft_keyboard::hardware_keys_lost();
    stream.keys(&queued());
    assert!(stream.holds_nothing());
    assert!(soft_keyboard::takes_command());

    // No Stream: Command is lumen's own text fields' again.
    soft_keyboard::want_hardware_keys(false);
    assert!(!soft_keyboard::takes_command());
    assert_eq!(press(&steps), [false; 4]);
}

#[test]
fn command_and_ctrl_together_are_one_ctrl_until_both_are_up() {
    for (first, second) in [(K::SuperLeft, K::ControlLeft), (K::ControlLeft, K::SuperLeft)] {
        let mut stream = Stream::new(CommandChoice::Ctrl, true, None);
        let sent = stream.keys(&[(first, DOWN), (second, DOWN), (first, UP)]);
        assert_eq!(sent, [key_packet(HostKey::LeftCtrl, DOWN, Modifiers::CTRL)]);
        let sent = stream.keys(&[(second, UP)]);
        assert_eq!(sent, [key_packet(HostKey::LeftCtrl, UP, Modifiers::NONE)]);
        assert!(stream.holds_nothing());
    }
}

#[test]
fn losing_focus_or_the_grab_lets_go_of_ctrl() {
    let held = [(K::SuperRight, DOWN), (K::ControlRight, DOWN), (K::KeyC, DOWN)];
    let mut stream = Stream::new(CommandChoice::Ctrl, true, None);
    stream.keys(&held);
    let ups = stream_focus::lost(&mut stream.engine, &mut stream.keyboard, &mut HostMouse::default());
    assert_eq!(ups.len(), 2, "C and one Ctrl: {ups:?}");
    assert!(stream.holds_nothing());

    let mut stream = Stream::new(CommandChoice::Ctrl, true, None);
    stream.keys(&held);
    let ups = stream.engine.set_grabbed(false);
    assert_eq!(stream.outputs(ups).len(), 2);
    // Their later releases, and repeats before them, send nothing more.
    let late = [(K::SuperRight, DOWN), (K::KeyC, UP), (K::ControlRight, UP), (K::SuperRight, UP)];
    assert_eq!(stream.keys(&late), []);
    assert!(stream.holds_nothing());
}

#[test]
fn the_key_combo_prefix_sees_the_real_keys() {
    // Prefix+S is Stats.
    let run = |prefix, held: &[K]| {
        let mut stream = Stream::new(CommandChoice::Ctrl, false, prefix);
        let mut steps: Vec<_> = held.iter().map(|&k| (k, DOWN)).collect();
        steps.extend([(K::KeyS, DOWN), (K::KeyS, UP)]);
        steps.extend(held.iter().map(|&k| (k, UP)));
        stream.keys(&steps);
        assert!(stream.holds_nothing());
        stream.actions
    };
    let stats = [Action::ToggleStats];
    assert_eq!(run(None, &[K::ControlLeft, K::AltLeft, K::ShiftLeft]), stats);
    // Command is no Ctrl to lumen, and still the Super of the Ctrl+Super prefix.
    assert_eq!(run(None, &[K::SuperLeft, K::AltLeft, K::ShiftLeft]), []);
    assert_eq!(run(Some(PrefixChoice::CtrlSuper), &[K::ControlLeft, K::SuperLeft]), stats);
}

#[test]
fn a_host_key_combo_keeps_its_super() {
    use lumen_input::Key;
    let mut stream = Stream::new(CommandChoice::Ctrl, false, None);
    let outputs = stream.engine.send_chord(&[Key::LeftSuper, Key::D]);
    let sent = stream.outputs(outputs);
    assert_eq!(sent[0], key_packet(HostKey::LeftSuper, DOWN, Modifiers::META));
    assert_eq!(sent.len(), 4);
    assert!(stream.holds_nothing());
}

#[test]
fn the_setting_is_kept_in_the_settings_file() {
    let mut config = AppConfig::default();
    config.settings.command_key = CommandChoice::Ctrl;
    let back = AppConfig::from_toml(&config.to_toml()).expect("lumen.toml");
    assert_eq!(back.settings.command_key, CommandChoice::Ctrl);
    let older = AppConfig::from_toml("[settings]\nfps = 60\n").expect("a file from before the setting");
    assert_eq!(older.settings.command_key, CommandChoice::Super);
}
