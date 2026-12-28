//! Portrait mode: the Stream sizes asked for in landscape, in portrait and after the device turns, and the
//! choice between a turned Host display and a picture turned here (Sunshine).

use std::time::{Duration, Instant};

use lumen_app::launch_or_resume::HostApp;
use lumen_app::portrait::{self, Orientation, OrientationWatch, Strategy, StreamPlan, unrotate};
use lumen_app::portrait::{PortraitChoice, PortraitNotice, no_tall_desktop_reason};
use lumen_app::resolution::{Limits, ResolutionChoice, stream_size};
use lumen_app::stats::NOTICE_FOR;
use lumen_proto::http::{App, HostKind, ServerInfo};
use lumen_render::Rotation;

const FULL_HD: ResolutionChoice = ResolutionChoice::Fixed {
    width: 1920,
    height: 1080,
};

fn picks(
    choice: ResolutionChoice,
    window: (u32, u32),
    portrait: bool,
    follows_device: bool,
    strategy: Strategy,
) -> StreamPlan {
    let base = stream_size(choice, window, Limits::DEFAULT);
    portrait::plan(
        base,
        Orientation::wanted(portrait, follows_device, window),
        strategy,
    )
}

#[test]
fn landscape_keeps_the_chosen_size() {
    for strategy in [Strategy::HostDisplay, Strategy::RotateLocally] {
        assert_eq!(
            picks(FULL_HD, (2560, 1440), false, false, strategy),
            StreamPlan {
                size: (1920, 1080),
                rotation: Rotation::None
            }
        );
        assert_eq!(
            picks(
                ResolutionChoice::FollowWindow,
                (1600, 900),
                false,
                false,
                strategy
            ),
            StreamPlan {
                size: (1600, 900),
                rotation: Rotation::None
            }
        );
    }
}

#[test]
fn portrait_on_apollo_asks_for_the_turned_size() {
    assert_eq!(
        picks(FULL_HD, (2560, 1440), true, false, Strategy::HostDisplay),
        StreamPlan {
            size: (1080, 1920),
            rotation: Rotation::None
        }
    );
    // Following the window: the window's size, turned.
    assert_eq!(
        picks(
            ResolutionChoice::FollowWindow,
            (1600, 900),
            true,
            false,
            Strategy::HostDisplay
        ),
        StreamPlan {
            size: (900, 1600),
            rotation: Rotation::None
        }
    );
    // A size that is already tall stays as it is.
    assert_eq!(
        picks(
            ResolutionChoice::Fixed {
                width: 1080,
                height: 1920
            },
            (1920, 1080),
            true,
            false,
            Strategy::HostDisplay
        )
        .size,
        (1080, 1920)
    );
}

#[test]
fn portrait_on_sunshine_turns_the_picture_here() {
    // The Host keeps a wide picture; the presenter shows it a quarter turn clockwise.
    assert_eq!(
        picks(FULL_HD, (2560, 1440), true, false, Strategy::RotateLocally),
        StreamPlan {
            size: (1920, 1080),
            rotation: Rotation::Cw90
        }
    );
    // A tall window followed in portrait: the Host gets the wide size with the same pixels.
    assert_eq!(
        picks(
            ResolutionChoice::FollowWindow,
            (1080, 1920),
            true,
            false,
            Strategy::RotateLocally
        ),
        StreamPlan {
            size: (1920, 1080),
            rotation: Rotation::Cw90
        }
    );
    // A square picture needs no turn.
    assert_eq!(
        portrait::plan(
            (1024, 1024),
            Some(Orientation::Portrait),
            Strategy::RotateLocally
        ),
        StreamPlan {
            size: (1024, 1024),
            rotation: Rotation::None
        }
    );
}

#[test]
fn phones_follow_the_device_rotation() {
    let mut watch = OrientationWatch::default();
    // The first size only sets the start.
    assert_eq!(watch.window_resized((1080, 2400)), None);
    // Same shape, other size (the keyboard showed): no turn.
    assert_eq!(watch.window_resized((1080, 1600)), None);
    // Hidden window: ignored.
    assert_eq!(watch.window_resized((0, 0)), None);
    assert_eq!(
        watch.window_resized((2400, 1080)),
        Some(Orientation::Landscape)
    );
    assert_eq!(watch.window_resized((2400, 1000)), None);
    assert_eq!(
        watch.window_resized((1080, 2400)),
        Some(Orientation::Portrait)
    );

    // On a phone the window's shape wins over the Portrait setting.
    let held_up = picks(FULL_HD, (1080, 2400), false, true, Strategy::HostDisplay);
    assert_eq!(held_up.size, (1080, 1920));
    let turned = picks(FULL_HD, (2400, 1080), true, true, Strategy::HostDisplay);
    assert_eq!(turned.size, (1920, 1080));
    // On Sunshine a wide Stream, shown upright while the phone is held up (B25; see
    // `follow_device_on_a_phone_shows_a_wide_host_upright`).
    let turned = picks(FULL_HD, (2400, 1080), false, true, Strategy::RotateLocally);
    assert_eq!(
        (turned.size, turned.rotation),
        ((1920, 1080), Rotation::None)
    );
}

#[test]
fn sunshine_falls_back_to_turning_the_picture() {
    use Strategy::*;
    // Sunshine has no virtual display, whatever the setting says.
    assert_eq!(
        Strategy::choose(HostKind::Sunshine, true, None, None),
        RotateLocally
    );
    assert_eq!(
        Strategy::choose(HostKind::Sunshine, false, None, None),
        RotateLocally
    );
    // Apollo with its virtual display makes a display of the turned shape.
    assert_eq!(
        Strategy::choose(HostKind::Apollo, true, Some(true), Some(true)),
        HostDisplay
    );
    assert_eq!(
        Strategy::choose(HostKind::Apollo, true, None, None),
        HostDisplay
    );
    // Apollo without one (setting off, or the Host says it cannot) streams its physical screen.
    assert_eq!(
        Strategy::choose(HostKind::Apollo, false, Some(true), Some(true)),
        RotateLocally
    );
    assert_eq!(
        Strategy::choose(HostKind::Apollo, true, Some(false), None),
        RotateLocally
    );
    assert_eq!(
        Strategy::choose(HostKind::Apollo, true, Some(true), Some(false)),
        RotateLocally
    );
}

#[test]
fn strategy_from_serverinfo() {
    let xml = |extra: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><root status_code=\"200\"><hostname>h</hostname>\
             <appversion>7.1.431.-1</appversion><uniqueid>u</uniqueid>{extra}</root>"
        )
    };
    let sunshine = ServerInfo::parse(&xml("")).unwrap();
    assert_eq!(sunshine.kind(), HostKind::Sunshine);
    assert_eq!(Strategy::for_host(&sunshine, true), Strategy::RotateLocally);
    let apollo = ServerInfo::parse(&xml(
        "<VirtualDisplayCapable>true</VirtualDisplayCapable><VirtualDisplayDriverReady>true</VirtualDisplayDriverReady>",
    ))
    .unwrap();
    assert_eq!(apollo.kind(), HostKind::Apollo);
    assert_eq!(Strategy::for_host(&apollo, true), Strategy::HostDisplay);
    assert_eq!(Strategy::for_host(&apollo, false), Strategy::RotateLocally);
}

#[test]
fn mouse_on_a_turned_picture_lands_in_the_stream_axes() {
    // A 1920x1080 Stream shown a quarter turn clockwise in a 540x960 rectangle.
    let shown = (540.0, 960.0);
    // The picture's top-left corner is at the screen's top-right.
    assert_eq!(
        unrotate((540.0, 0.0), shown, Rotation::Cw90),
        ((0.0, 0.0), (960.0, 540.0))
    );
    // The screen's top-left is the picture's bottom-left.
    assert_eq!(
        unrotate((0.0, 0.0), shown, Rotation::Cw90),
        ((0.0, 540.0), (960.0, 540.0))
    );
    // The screen's bottom-left is the picture's bottom-right.
    assert_eq!(
        unrotate((0.0, 960.0), shown, Rotation::Cw90).0,
        (960.0, 540.0)
    );
    assert_eq!(
        unrotate((10.0, 20.0), shown, Rotation::None),
        ((10.0, 20.0), shown)
    );
    assert_eq!(
        unrotate((0.0, 0.0), (960.0, 540.0), Rotation::Half).0,
        (960.0, 540.0)
    );
    assert_eq!(
        unrotate((0.0, 0.0), shown, Rotation::Ccw90),
        ((960.0, 0.0), (960.0, 540.0))
    );
}

#[test]
fn follow_device_on_a_phone_shows_a_wide_host_upright() {
    use lumen_app::portrait::PortraitChoice;
    // B25: an iPhone held upright on Sunshine (no tall Host display): the wide desktop stays upright and is
    // fitted in the window, not turned a quarter turn.
    let window = (1179, 2556);
    let base = stream_size(FULL_HD, window, Limits::DEFAULT);
    let upright = PortraitChoice::FollowDevice.plan(base, window, true, Strategy::RotateLocally);
    assert_eq!(
        upright,
        StreamPlan {
            size: (1920, 1080),
            rotation: Rotation::None
        }
    );
    // The same with the Stream size following the (tall) window: the Host still gets a wide size.
    let follow = stream_size(ResolutionChoice::FollowWindow, window, Limits::DEFAULT);
    let upright = PortraitChoice::FollowDevice.plan(follow, window, true, Strategy::RotateLocally);
    assert_eq!(upright.rotation, Rotation::None);
    assert!(upright.size.0 > upright.size.1);
    // Always still turns the picture on such a Host.
    assert_eq!(
        PortraitChoice::Always
            .plan(base, window, true, Strategy::RotateLocally)
            .rotation,
        Rotation::Cw90
    );
    // A Host that makes a tall display still gets a tall size on an upright phone.
    assert_eq!(
        PortraitChoice::FollowDevice.plan(base, window, true, Strategy::HostDisplay),
        StreamPlan {
            size: (1080, 1920),
            rotation: Rotation::None
        }
    );
}

#[test]
fn follow_device_in_a_tall_desktop_window_shows_a_wide_host_upright() {
    // B43: a half-width and a tall window on a computer, with Sunshine (no tall Host display): the wide desktop
    // stays upright, whether the Stream size is fixed or follows the window.
    let follow = PortraitChoice::FollowDevice;
    for window in [(960, 1080), (1080, 1920)] {
        for choice in [FULL_HD, ResolutionChoice::FollowWindow] {
            let base = stream_size(choice, window, Limits::DEFAULT);
            let shown = follow.plan(base, window, false, Strategy::RotateLocally);
            assert_eq!(shown.rotation, Rotation::None, "{window:?} {choice:?}");
            assert!(shown.size.0 > shown.size.1, "{window:?} {choice:?}");

            // The Portrait Key combo still changes the picture, and pressing it again goes back.
            let turned = follow.toggled(follow, window, false, Strategy::RotateLocally);
            assert_eq!(turned, PortraitChoice::Always);
            assert_eq!(
                turned.toggled(follow, window, false, Strategy::RotateLocally),
                follow
            );

            // Always still turns the picture.
            assert_eq!(
                PortraitChoice::Always
                    .plan(base, window, false, Strategy::RotateLocally)
                    .rotation,
                Rotation::Cw90
            );

            // A Host that can make a tall display is still asked for one.
            let tall = follow.plan(base, window, false, Strategy::HostDisplay);
            assert_eq!(tall.rotation, Rotation::None);
            assert!(tall.size.1 > tall.size.0, "{window:?} {choice:?}");
        }
    }
}

/// The width a Host's screen of shape `screen` has in `window`: the Host fits it in a Stream of `size` with bars of
/// its own, and lumen fits that picture, not turned, in the window.
fn desktop_width(screen: (u32, u32), size: (u32, u32), window: (u32, u32)) -> f64 {
    let fit = |inner: (f64, f64), outer: (f64, f64)| (outer.0 / inner.0).min(outer.1 / inner.1);
    let f = |s: (u32, u32)| (s.0 as f64, s.1 as f64);
    let in_stream = f(screen).0 * fit(f(screen), f(size));
    in_stream * fit(f(size), f(window))
}

#[test]
fn a_wide_host_fills_the_width_of_a_narrow_window() {
    // B68: the window's sides swapped (560x1080 as 1080x560) are wider than a 16:9 screen, so Sunshine added
    // bars at the sides too. A desktop window, and an iPhone held upright.
    for (window, phone, size) in [
        ((560, 1080), false, (1080, 608)),
        ((1179, 2556), true, (2556, 1438)),
    ] {
        let base = stream_size(ResolutionChoice::FollowWindow, window, Limits::DEFAULT);
        for choice in [PortraitChoice::FollowDevice, PortraitChoice::Off] {
            let shown = choice.plan(base, window, phone, Strategy::RotateLocally);
            assert_eq!(shown.rotation, Rotation::None);
            // A 16:9 screen, and a wider one, reach both sides (to a pixel).
            for screen in [(1920, 1080), (3440, 1440)] {
                let width = desktop_width(screen, shown.size, window);
                assert!(
                    width > window.0 as f64 - 1.0,
                    "{screen:?} in {window:?}: {width} wide, asked for {:?}",
                    shown.size
                );
            }
            assert_eq!(shown.size, size);
        }
        // Turned a quarter (Always), the window's own size with its sides swapped still shows 1:1.
        let turned = PortraitChoice::Always.plan(base, window, phone, Strategy::RotateLocally);
        assert_eq!(turned.rotation, Rotation::Cw90);
        assert_eq!(turned.size, (base.1, base.0));
    }
}

#[test]
fn only_a_narrow_window_that_the_stream_follows_gets_a_taller_size() {
    let plan = |choice, window, strategy| {
        let base = stream_size(choice, window, Limits::DEFAULT);
        PortraitChoice::FollowDevice
            .plan(base, window, false, strategy)
            .size
    };
    let follow = ResolutionChoice::FollowWindow;
    let local = Strategy::RotateLocally;
    // Swapped, a half-width window is less wide than 16:9: the desktop already reaches both sides.
    assert_eq!(plan(follow, (960, 1080), local), (1080, 960));
    // A wide window keeps its own size, however low it is.
    assert_eq!(plan(follow, (1600, 500), local), (1600, 500));
    // A chosen size stays as chosen.
    let fixed = |width, height| ResolutionChoice::Fixed { width, height };
    assert_eq!(plan(fixed(2560, 1080), (560, 1080), local), (2560, 1080));
    assert_eq!(plan(fixed(1080, 2560), (560, 1080), local), (2560, 1080));
    // A Host that makes a tall display gets the window's size.
    assert_eq!(
        plan(follow, (560, 1080), Strategy::HostDisplay),
        (560, 1080)
    );
}

#[test]
fn portrait_on_an_upright_phone_with_a_wide_host_changes_the_picture() {
    use lumen_app::portrait::PortraitChoice;
    // B30: an iPhone held upright on Sunshine (no tall Host display), Portrait set to Follow device. Follow
    // device keeps the wide desktop upright (B25), so Portrait must change the picture, not go to Off, which
    // shows the same.
    let window = (1179, 2556);
    let base = stream_size(FULL_HD, window, Limits::DEFAULT);
    let strategy = Strategy::RotateLocally;
    let now = PortraitChoice::FollowDevice;
    let before = now.plan(base, window, true, strategy);
    let after = now.toggled(PortraitChoice::FollowDevice, window, true, strategy);
    let turned = after.plan(base, window, true, strategy);
    assert_ne!(turned, before);
    assert_eq!(turned.rotation, Rotation::Cw90);
    // Pressing Portrait again goes back to the setting: the wide desktop upright again.
    let back = after.toggled(PortraitChoice::FollowDevice, window, true, strategy);
    assert_eq!(back.plan(base, window, true, strategy), before);
}

/// Serverinfo of a Host with these Apollo fields (none: Sunshine).
fn serverinfo(extra: &str) -> ServerInfo {
    ServerInfo::parse(&format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><root status_code=\"200\"><hostname>h</hostname>\
         <appversion>7.1.431.-1</appversion><uniqueid>u</uniqueid>{extra}</root>"
    ))
    .unwrap()
}

#[test]
fn apollo_without_a_ready_virtual_display_says_why_portrait_is_wide() {
    let not_ready = serverinfo(
        "<VirtualDisplayCapable>true</VirtualDisplayCapable><VirtualDisplayDriverReady>false</VirtualDisplayDriverReady>",
    );
    let not_capable = serverinfo("<VirtualDisplayCapable>false</VirtualDisplayCapable>");
    let tall = Some(Orientation::Portrait);

    let reason = no_tall_desktop_reason(&not_ready, true, tall).unwrap();
    assert!(reason.contains("driver is not ready"), "{reason}");
    let reason = no_tall_desktop_reason(&not_capable, true, tall).unwrap();
    assert!(reason.contains("cannot make a virtual display"), "{reason}");

    // An upright phone at Follow device wanted a tall desktop, though it shows the wide one upright.
    let upright = PortraitChoice::FollowDevice.orientation((1179, 2556));
    assert!(no_tall_desktop_reason(&not_ready, true, upright).is_some());

    // Nothing to say: a wide Stream is wanted, or the Virtual display setting is off.
    for wide in [
        None,
        PortraitChoice::Off.orientation((1179, 2556)),
        PortraitChoice::FollowDevice.orientation((2556, 1179)),
    ] {
        assert_eq!(no_tall_desktop_reason(&not_ready, true, wide), None);
    }
    assert_eq!(no_tall_desktop_reason(&not_ready, false, tall), None);
}

#[test]
fn hosts_that_turn_or_never_promised_to_say_nothing_about_portrait() {
    let tall = Some(Orientation::Portrait);
    let ready = serverinfo(
        "<VirtualDisplayCapable>true</VirtualDisplayCapable><VirtualDisplayDriverReady>true</VirtualDisplayDriverReady>",
    );
    // An older Apollo leaves the driver out: it is taken as ready.
    let older = serverinfo("<VirtualDisplayCapable>true</VirtualDisplayCapable>");
    let sunshine = serverinfo("");
    for host in [&ready, &older, &sunshine] {
        assert_eq!(no_tall_desktop_reason(host, true, tall), None);
    }
}

#[test]
fn the_portrait_notice_shows_once_a_stream_for_its_time() {
    let start = Instant::now();
    let mut n = PortraitNotice::default();
    assert!(n.update(Some("why")));
    // It waits while the Stream is set up, or another notice is in its place, however long that takes.
    n.tick(false, start + Duration::from_secs(60));
    assert_eq!((n.text(), n.until()), (Some("why"), None));
    // Then it has its whole time.
    let seen = start + Duration::from_secs(60);
    n.tick(true, seen);
    assert_eq!(n.until(), Some(seen + NOTICE_FOR));
    n.tick(true, seen + NOTICE_FOR - Duration::from_millis(1));
    assert_eq!(n.text(), Some("why"));
    n.tick(true, seen + NOTICE_FOR);
    assert_eq!(n.text(), None);
    // A resize or another turn does not say it again.
    assert!(!n.update(Some("why")));
    assert_eq!(n.text(), None);
}

#[test]
fn a_portrait_notice_cut_off_by_a_restart_gets_its_whole_time_again() {
    let start = Instant::now();
    let mut n = PortraitNotice::default();
    n.update(Some("why"));
    n.tick(true, start);
    // The Host drops the Stream a second in, and the restart takes longer than the notice's time.
    n.tick(false, start + Duration::from_secs(1));
    let back = start + Duration::from_secs(60);
    n.tick(false, back);
    assert_eq!((n.text(), n.until()), (Some("why"), None));
    n.tick(true, back);
    assert_eq!(n.until(), Some(back + NOTICE_FOR));
}

#[test]
fn the_portrait_notice_goes_when_the_stream_turns_wide() {
    let now = Instant::now();
    let mut n = PortraitNotice::default();
    // Turned wide before the picture came: it goes, and is said when portrait is wanted again.
    assert!(n.update(Some("why")));
    assert!(!n.update(None));
    assert_eq!(n.text(), None);
    assert!(n.update(Some("why")));
    // Turned wide while it shows: it goes, and was said.
    n.tick(true, now);
    n.update(None);
    assert_eq!(n.text(), None);
    assert!(!n.update(Some("why")));
}

/// Apollo makes a Virtual display for its built-in Virtual Display app even with lumen's setting off (B119), so a
/// tall window gets a tall Stream there. Desktop, and any app the Stream did not ask for, stay as they were.
#[test]
fn apollos_virtual_display_app_takes_a_tall_windows_shape_with_the_setting_off() {
    const BUILT_IN: &str = "8902CB19-674A-403D-A587-41B092E900BA";
    let info = |extra: &str| {
        ServerInfo::parse(&format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><root status_code=\"200\"><hostname>h</hostname>\
             <appversion>7.1.431.-1</appversion><uniqueid>u</uniqueid>{extra}</root>"
        ))
        .unwrap()
    };
    let apollo = info("<VirtualDisplayCapable>true</VirtualDisplayCapable>");
    let app = |id, title: &str, uuid: &str| App {
        id,
        title: title.into(),
        hdr_supported: false,
        uuid: Some(uuid.into()),
        idx: None,
    };
    let built_in = app(9, "Virtual Display", BUILT_IN);
    let desktop = app(1, "Desktop", "11111111-2222-3333-4444-555555555555");
    let window = (960, 1080);
    let base = stream_size(ResolutionChoice::FollowWindow, window, Limits::DEFAULT);
    let plan = |info: &ServerInfo, app: &App, running: Option<&App>| {
        let running = running.map(HostApp::from);
        let strategy = Strategy::for_app(info, false, app, running.as_ref());
        PortraitChoice::FollowDevice.plan(base, window, false, strategy)
    };
    let upright = |size| StreamPlan {
        size,
        rotation: Rotation::None,
    };

    assert_eq!(plan(&apollo, &built_in, Some(&built_in)), upright((960, 1080)));

    let wide = upright((1080, 960));
    assert_eq!(plan(&apollo, &desktop, Some(&desktop)), wide);
    assert_eq!(plan(&apollo, &desktop, Some(&built_in)), wide);
    assert_eq!(plan(&apollo, &built_in, Some(&desktop)), wide);
    assert_eq!(plan(&apollo, &built_in, None), wide, "not known which app runs");
    // An app of the person's with the same name is not the built-in one.
    let same_name = app(10, "Virtual Display", "22222222-2222-3333-4444-555555555555");
    assert_eq!(plan(&apollo, &same_name, Some(&same_name)), wide);
    // This Host cannot make a Virtual display at all.
    let incapable = info("<VirtualDisplayCapable>false</VirtualDisplayCapable>");
    assert_eq!(plan(&incapable, &built_in, Some(&built_in)), wide);
}
