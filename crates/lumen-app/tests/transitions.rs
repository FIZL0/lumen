//! The moves between lumen's own screens (Settings pushed and popped, sheets, alerts) and the connecting HUD, frame
//! by frame without a GPU: where things are at the start, in the middle and at the end, that a move can be turned
//! round, and that no frame is asked for once nothing moves.

use egui::epaint::MarginF32;
use lumen_app::hosts::HostRow;
use lumen_app::shell::connecting::{Answer, Connect};
use lumen_app::shell::phone_shots::{
    EdgeMenuFrame, EdgeMenuRun, HostListFrame, HostListRun, moving_context, painted,
};
use lumen_app::shell::transition::{self, MOVE, Motion, ease, pop_scale};

/// An upright phone, in points.
const SCREEN: egui::Vec2 = egui::vec2(390.0, 844.0);
/// A frame at 60 a second.
const FRAME: f64 = 1.0 / 60.0;

fn click(pos: egui::Pos2) -> Vec<egui::Event> {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    vec![egui::Event::PointerMoved(pos), button(true), button(false)]
}

fn escape() -> Vec<egui::Event> {
    vec![egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.0
}

// ---- The curve and the clock ----

#[test]
fn the_ease_is_ioss() {
    assert_eq!((ease(0.0), ease(1.0)), (0.0, 1.0));
    assert!((ease(0.5) - 0.5).abs() < 1e-4);
    // cubic-bezier(0.42, 0, 0.58, 1), as browsers draw it.
    assert!((ease(0.25) - 0.129).abs() < 0.002, "{}", ease(0.25));
    for i in 0..100 {
        let t = i as f32 / 100.0;
        assert!(ease(t) <= ease(t + 0.01));
        assert!((ease(t) + ease(1.0 - t) - 1.0).abs() < 1e-3);
    }
}

#[test]
fn a_motion_turned_round_goes_on_from_where_it_is() {
    let mut m = Motion::new(0.0, 1.0, 10.0, 0.4);
    assert_eq!(m.progress(10.0), 0.0);
    assert!((m.progress(10.1) - 0.25).abs() < 1e-4);
    m.turn(0.0, 10.1);
    assert!((m.progress(10.1) - 0.25).abs() < 1e-4, "no jump");
    assert!(m.moving(10.15));
    // A quarter of the way back takes a quarter of the time.
    assert!(!m.moving(10.21));
    assert_eq!(m.progress(10.21), 0.0);
}

#[test]
fn an_alert_pops_past_its_size_and_settles() {
    assert!(pop_scale(0.0) < 0.6);
    assert!(pop_scale(0.5) > 1.05);
    assert!(pop_scale(0.75) < 1.0);
    assert_eq!(pop_scale(1.0), 1.0);
}

// ---- Settings and sheets on the Host list ----

/// An iPhone's status bar and home indicator: what tells a phone's screen from a computer's small window.
const INSETS: MarginF32 = MarginF32 {
    left: 0.0,
    right: 0.0,
    top: 59.0,
    bottom: 34.0,
};

struct Phone {
    run: HostListRun,
    time: f64,
}

impl Phone {
    /// The Host list with nothing moving.
    fn new() -> Phone {
        let mut phone = Phone {
            run: HostListRun::new(SCREEN, INSETS),
            time: 0.0,
        };
        for _ in 0..4 {
            phone.after(1.0, vec![]);
        }
        phone
    }

    /// The frame `secs` after the last one.
    fn after(&mut self, secs: f64, events: Vec<egui::Event>) -> HostListFrame {
        self.time += secs;
        let rows = [HostRow {
            name: "studio".into(),
            unique_id: "id-studio".into(),
            addresses: vec!["100.64.1.7:47989".into()],
            route: "Tailscale",
            saved: true,
            paired: true,
            forgot_us: false,
            online: true,
            busy: false,
            mac: None,
        }];
        self.run.frame(self.time, false, &rows, events)
    }

    /// Taps the control called `label`.
    fn tap(&mut self, label: &str) -> HostListFrame {
        let at = self.after(FRAME, vec![]).all(label)[0].center();
        self.after(FRAME, click(at))
    }
}

/// Where the text `text` is painted from the left, if it is.
fn left(frame: &HostListFrame, text: &str) -> Option<f32> {
    let mut found = frame.painted.iter().filter(|(t, _)| t == text);
    found.next().map(|(_, r)| r.left())
}

fn top(frame: &HostListFrame, text: &str) -> Option<f32> {
    let mut found = frame.painted.iter().filter(|(t, _)| t == text);
    found.next().map(|(_, r)| r.top())
}

/// Draws a frame every 1/60 s until none is asked for; how many it took.
fn until_still(phone: &mut Phone) -> usize {
    for n in 0..240 {
        if !phone.after(FRAME, vec![]).moving {
            return n;
        }
    }
    panic!("still asking for frames after 4 seconds");
}

#[test]
fn settings_pushes_in_from_the_right_and_then_asks_for_no_frame() {
    let mut phone = Phone::new();
    let list = phone.after(FRAME, vec![]);
    assert!(!list.moving, "the idle Host list asks for no frame");
    let list_at = left(&list, "My computers").unwrap();
    phone.tap("Settings");

    let start = phone.after(FRAME, vec![]);
    assert!(start.moving);
    assert!(close(left(&start, "My computers").unwrap(), list_at));
    // The Display heading of the Settings screen, a screen's width to the right.
    let display_from = left(&start, "Display").unwrap();
    assert!(display_from >= SCREEN.x);

    let middle = phone.after(MOVE / 2.0, vec![]);
    let half = SCREEN.x / 2.0;
    assert!(close(
        left(&middle, "My computers").unwrap(),
        list_at - half
    ));
    assert!(close(
        left(&middle, "Display").unwrap(),
        display_from - half
    ));

    let end = phone.after(MOVE / 2.0 + 0.001, vec![]);
    assert!(close(
        left(&end, "Display").unwrap(),
        display_from - SCREEN.x
    ));
    assert_eq!(left(&end, "My computers"), None, "the list is gone");
    assert!(until_still(&mut phone) <= 3);
}

#[test]
fn back_during_a_push_turns_it_round_from_where_it_is() {
    let mut phone = Phone::new();
    phone.tap("Settings");
    phone.after(FRAME, vec![]);
    let there = phone.after(0.12, escape());
    let at = left(&there, "Display").unwrap();
    let turned = phone.after(0.0, vec![]);
    assert!(close(left(&turned, "Display").unwrap(), at), "no jump");
    let back = phone.after(0.06, vec![]);
    assert!(left(&back, "Display").unwrap() > at, "on its way out");
    let home = phone.after(0.07, vec![]);
    assert_eq!(left(&home, "Display"), None);
    assert!(
        close(left(&home, "My computers").unwrap(), 19.0),
        "{:?}",
        left(&home, "My computers")
    );
    assert!(until_still(&mut phone) <= 3);
}

#[test]
fn a_settings_list_pushes_too_and_back_pops_it() {
    let mut phone = Phone::new();
    phone.tap("Settings");
    phone.after(1.0, vec![]);
    let settings = phone.after(1.0, vec![]);
    let row = settings
        .parts
        .iter()
        .find(|(l, _)| l.starts_with("Resolution, "));
    let at = row.expect("the Resolution row").1.center();
    let display_at = left(&settings, "Display").unwrap();
    phone.after(FRAME, click(at));
    phone.after(FRAME, vec![]);
    let middle = phone.after(MOVE / 2.0, vec![]);
    let half = SCREEN.x / 2.0;
    assert!(close(left(&middle, "Display").unwrap(), display_at - half));
    assert!(left(&middle, "1920x1080").unwrap() > half);
    let end = phone.after(MOVE, vec![]);
    assert_eq!(left(&end, "Display"), None);
    phone.after(FRAME, escape());
    phone.after(FRAME, vec![]);
    let middle = phone.after(MOVE / 2.0, vec![]);
    assert!(close(left(&middle, "Display").unwrap(), display_at - half));
    assert!(until_still(&mut phone) > 3, "it goes on");
}

#[test]
fn a_sheet_slides_up_and_down_again() {
    let mut phone = Phone::new();
    phone.tap("Details");
    let start = phone.after(FRAME, vec![]);
    assert!(start.moving);
    let from = top(&start, "Close").expect("the sheet is drawn");
    assert!(
        from > SCREEN.y - 100.0,
        "below or at the screen's bottom: {from}"
    );
    // The sheet was on its way from the tap's own frame.
    let middle = top(&phone.after(MOVE / 2.0 - FRAME, vec![]), "Close").unwrap();
    let end = top(&phone.after(MOVE, vec![]), "Close").unwrap();
    assert!(from > middle && middle > end, "{from} {middle} {end}");
    assert!(until_still(&mut phone) <= 3);

    // A tap where the button is now closes it, and it goes on down.
    phone.tap("Close");
    phone.after(FRAME, vec![]);
    let leaving = phone.after(MOVE / 2.0, vec![]);
    assert!(
        close(top(&leaving, "Close").unwrap(), middle),
        "the same way back"
    );
    assert!(leaving.all("Close").is_empty(), "it takes no taps");
    let gone = phone.after(MOVE, vec![]);
    assert_eq!(top(&gone, "Close"), None);
    assert!(until_still(&mut phone) <= 3);
}

#[test]
fn a_sheet_closed_halfway_goes_down_from_there() {
    let mut phone = Phone::new();
    phone.tap("Details");
    phone.after(FRAME, vec![]);
    let there = phone.after(0.15, escape());
    let at = top(&there, "Close").unwrap();
    let turned = phone.after(0.0, vec![]);
    assert!(close(top(&turned, "Close").unwrap(), at), "no jump");
    assert_eq!(top(&phone.after(0.2, vec![]), "Close"), None);
}

// ---- The Edge menu ----

/// A phone's safe area upright and sideways, and how high its soft keyboard is.
const EDGE_MENU_HOLDS: [(egui::Vec2, MarginF32, f32); 2] = [
    (
        SCREEN,
        MarginF32 {
            left: 0.0,
            right: 0.0,
            top: 59.0,
            bottom: 34.0,
        },
        336.0,
    ),
    (
        egui::vec2(844.0, 390.0),
        MarginF32 {
            left: 59.0,
            right: 59.0,
            top: 0.0,
            bottom: 21.0,
        },
        209.0,
    ),
];

fn close_to(a: egui::Rect, b: egui::Rect) -> bool {
    close(a.left(), b.left())
        && close(a.right(), b.right())
        && close(a.top(), b.top())
        && close(a.bottom(), b.bottom())
}

#[test]
fn the_edge_menu_slides_in_from_the_left_and_out_again() {
    for (size, insets, _) in EDGE_MENU_HOLDS {
        let mut run = EdgeMenuRun::new(size, insets);
        let rest = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, size.y));
        let left_by = |by: f32| rest.translate(egui::vec2(-by, 0.0));
        let at = |f: &EdgeMenuFrame| f.panel.expect("the panel is drawn");
        let quit = |f: &EdgeMenuFrame| {
            let found = f.painted.iter().find(|(t, _)| t == "End Stream");
            found.expect("End Stream").1
        };

        let start = run.frame(0.0, true, 0.0, vec![]);
        assert!(start.moving);
        assert!(start.panel.is_none(), "nothing shows yet: {:?}", start.panel);
        let half = run.frame(MOVE / 2.0, true, 0.0, vec![]);
        assert!(close_to(at(&half), left_by(150.0)), "{:?}", half.panel);
        let end = run.frame(1.0, true, 0.0, vec![]);
        assert!(close_to(at(&end), rest), "{:?}", end.panel);
        assert!(close(quit(&half).top(), quit(&end).top()), "only sideways");
        assert!(close(quit(&half).left(), quit(&end).left() - 150.0));
        run.frame(1.1, true, 0.0, vec![]);
        assert!(!run.frame(1.2, true, 0.0, vec![]).moving);

        // Closed: out the same way, then nothing is left and no frame is asked for.
        run.frame(2.0, false, 0.0, vec![]);
        let leaving = run.frame(2.0 + MOVE / 2.0, false, 0.0, vec![]);
        assert!(leaving.moving);
        assert!(close_to(at(&leaving), left_by(150.0)), "{:?}", leaving.panel);
        let gone = run.frame(3.0, false, 0.0, vec![]);
        assert!(gone.panel.is_none() && gone.painted.is_empty());
        assert!(!run.frame(3.1, false, 0.0, vec![]).moving);
    }
}

#[test]
fn the_edge_menu_takes_at_most_85_percent_of_a_narrow_screen() {
    let mut run = EdgeMenuRun::new(egui::vec2(320.0, 568.0), MarginF32::ZERO);
    run.frame(0.0, true, 0.0, vec![]);
    let panel = run.frame(1.0, true, 0.0, vec![]).panel.unwrap();
    assert!(close(panel.right(), 272.0), "{panel:?}");
}

#[test]
fn the_edge_menus_rows_cancel_and_beside_take_taps_with_the_keyboard_up_or_down() {
    for (size, insets, keyboard) in EDGE_MENU_HOLDS {
        for keyboard in [0.0, keyboard] {
            let mut run = EdgeMenuRun::new(size, insets);
            run.frame(0.0, true, keyboard, vec![]);
            let there = run.frame(1.0, true, keyboard, vec![]);
            let mut time = 1.0;
            let mut tap = |at: egui::Pos2| {
                time += 1.0;
                run.frame(time, true, keyboard, click(at)).tap
            };
            // The first row and Cancel always show; the others can wait under a scroll.
            let place = |text: &str| there.painted.iter().find(|(t, _)| t == text).unwrap().1;
            let (row, cancel) = (place("End Stream"), place("Cancel"));
            let bottom = (size.y - keyboard).min(size.y - insets.bottom);
            for at in [row, cancel] {
                assert!(at.left() >= insets.left && at.top() >= insets.top, "{at:?}");
                assert!(at.right() <= 300.0 && at.bottom() <= bottom, "{at:?}");
            }
            assert_eq!(tap(row.center()).as_deref(), Some("End Stream"));
            assert_eq!(tap(cancel.center()).as_deref(), Some("Close"));
            let beside = egui::pos2(320.0, bottom / 2.0);
            assert_eq!(tap(beside).as_deref(), Some("Close"));
            assert_eq!(tap(egui::pos2(296.0, bottom / 2.0)), None, "on the panel");
            // The dimmed Stream closes it up to the screen's edges, the panel's ground nowhere.
            for y in [5.0, size.y - 5.0] {
                let beside = egui::pos2(size.x - 5.0, y);
                assert_eq!(tap(beside).as_deref(), Some("Close"), "{beside:?}");
                assert_eq!(tap(egui::pos2(5.0, y)), None, "on the panel at {y}");
            }
        }
    }
}

// ---- Connecting ----

/// A connect drawn as the app does: the HUD or the alert over what is there.
struct Connecting {
    ctx: egui::Context,
    connect: Connect,
    time: f64,
}

struct Frame {
    answer: Option<Answer>,
    /// How much of the Host list covers the Stream.
    cover: f32,
    texts: Vec<(String, egui::Rect)>,
    moving: bool,
}

impl Frame {
    fn shows(&self, text: &str) -> bool {
        self.texts.iter().any(|(t, _)| t == text)
    }

    fn centre(&self, text: &str) -> egui::Pos2 {
        let found = self.texts.iter().find(|(t, _)| t == text);
        found.expect(text).1.center()
    }
}

impl Connecting {
    fn new() -> Connecting {
        Connecting {
            ctx: moving_context(),
            connect: Connect::new("id-studio".into(), "studio".into()),
            time: 0.0,
        }
    }

    fn after(&mut self, secs: f64, events: Vec<egui::Event>) -> Frame {
        self.time += secs;
        let raw = egui::RawInput {
            time: Some(self.time),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            events,
            ..Default::default()
        };
        let (mut answer, mut cover) = (None, 0.0);
        let mut out = self.ctx.run_ui(raw, |ui| {
            cover = self.connect.cover(ui.ctx());
            answer = self.connect.show(ui);
            transition::end_frame(ui.ctx());
        });
        std::mem::take(&mut out.textures_delta).clear();
        Frame {
            answer,
            cover,
            texts: painted(&out),
            moving: out
                .viewport_output
                .values()
                .any(|v| v.repaint_delay.is_zero()),
        }
    }
}

#[test]
fn the_hud_stays_until_the_first_picture_and_then_fades() {
    let mut c = Connecting::new();
    assert_eq!(c.after(0.0, vec![]).cover, 1.0);
    for _ in 0..60 {
        let frame = c.after(0.5, vec![]);
        assert!(frame.shows("Connecting to studio") && frame.shows("Cancel"));
        assert_eq!(frame.cover, 1.0, "the Host list, not a black window");
        assert!(c.connect.waiting());
    }
    assert!(c.connect.first_picture());
    assert!(!c.connect.first_picture(), "only the first one counts");
    let start = c.after(FRAME, vec![]);
    assert_eq!(start.cover, 1.0, "no jump");
    let middle = c.after(MOVE / 2.0, vec![]);
    assert!((middle.cover - 0.5).abs() < 0.05, "{}", middle.cover);
    assert!(
        middle.shows("Connecting to studio"),
        "the HUD fades with it"
    );
    let end = c.after(MOVE, vec![]);
    assert_eq!(end.cover, 0.0);
    assert!(end.texts.is_empty());
    assert!(c.connect.over());
    let _ = c.after(FRAME, vec![]);
    assert!(!c.after(FRAME, vec![]).moving);
}

#[test]
fn cancel_and_escape_end_the_connect() {
    let mut c = Connecting::new();
    c.after(1.0, vec![]);
    c.after(1.0, vec![]);
    // Beside the HUD: nothing.
    assert_eq!(c.after(1.0, click(egui::pos2(30.0, 80.0))).answer, None);
    let at = c.after(1.0, vec![]).centre("Cancel");
    assert_eq!(c.after(1.0, click(at)).answer, Some(Answer::Cancel));
    assert_eq!(c.after(1.0, escape()).answer, Some(Answer::Cancel));

    // The app drops the connect then, and what it was doing ends.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (alive, ended) = tokio::sync::oneshot::channel::<()>();
        c.connect.set_task(tokio::spawn(async move {
            std::future::pending::<()>().await;
            drop(alive);
        }));
        drop(c.connect);
        let ended = tokio::time::timeout(std::time::Duration::from_secs(5), ended).await;
        assert!(ended.expect("the task ended").is_err());
    });
}

#[test]
fn a_failure_is_an_alert_with_try_again_and_cancel() {
    let mut c = Connecting::new();
    c.after(1.0, vec![]);
    c.connect.fail("The Host did not answer.".into());
    let start = c.after(FRAME, vec![]);
    assert!(start.moving);
    assert_eq!(start.cover, 1.0);
    c.after(1.0, vec![]);
    let there = c.after(1.0, vec![]);
    assert!(there.shows("Cannot Connect to studio") && there.shows("The Host did not answer."));
    assert!(!there.shows("Connecting to studio"), "the HUD left");
    assert!(!c.after(FRAME, vec![]).moving, "an alert that stands still");
    let (again, cancel) = (there.centre("Try Again"), there.centre("Cancel"));
    assert_eq!(c.after(1.0, click(again)).answer, Some(Answer::TryAgain));
    assert_eq!(c.after(1.0, click(cancel)).answer, Some(Answer::Cancel));
}

/// Try Again fails at once: the alert comes back while the last one still fades.
#[test]
fn an_alert_that_comes_back_while_it_fades_does_not_jump() {
    let mut c = Connecting::new();
    c.connect.fail("No.".into());
    c.after(1.0, vec![]);
    c.after(1.0, vec![]);
    let size = |f: &Frame| {
        let title = "Cannot Connect to studio";
        f.texts.iter().find(|(t, _)| t == title).unwrap().1.width()
    };
    let full = size(&c.after(1.0, vec![]));
    c.connect = Connect::new("id-studio".into(), "studio".into());
    c.after(FRAME, vec![]);
    assert!(
        close(size(&c.after(0.2, vec![])), full),
        "it fades at its size"
    );
    c.connect.fail("No.".into());
    for _ in 0..20 {
        assert!(close(size(&c.after(FRAME, vec![])), full));
    }
}
