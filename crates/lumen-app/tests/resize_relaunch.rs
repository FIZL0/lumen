//! A resize or a turned phone on an Apollo Host with the Virtual display: Desktop is relaunched at the new size,
//! any other app stays open (B110).

use lumen_app::resolution::SizeChange;
use lumen_proto::http::{APOLLO_PERMISSION_DENIED_APP_ID, App, HostKind};

fn app(id: u32, title: &str) -> App {
    App {
        id,
        title: title.into(),
        hdr_supported: false,
        uuid: None,
        idx: None,
    }
}

fn on_apollo(app: &App, running: Option<u32>) -> SizeChange {
    SizeChange::choose(HostKind::Apollo, true, app, running)
}

#[test]
fn desktop_relaunches_for_the_new_size() {
    for desktop in [
        app(881448767, "Desktop"),
        app(7, "desktop"),
        app(8, "Desktop (fallback)"),
        app(APOLLO_PERMISSION_DENIED_APP_ID, "Permission Denied"),
    ] {
        let change = on_apollo(&desktop, Some(desktop.id));
        assert_eq!(change, SizeChange::Relaunch, "{}", desktop.title);
        assert_eq!(change.notice(&desktop, Some(desktop.id)), None);
    }
}

#[test]
fn another_app_stays_open_and_the_line_says_how_to_get_the_shape() {
    let notepad = app(42, "Notepad");
    let change = on_apollo(&notepad, Some(42));
    assert_eq!(change, SizeChange::KeepApp);
    assert_eq!(
        change.notice(&notepad, Some(42)).as_deref(),
        Some("To get the new shape, close Notepad and open it again.")
    );
}

/// The Stream resumed what already ran, so the app asked for says nothing about what `/cancel` would close.
#[test]
fn an_app_that_ran_before_the_stream_stays_open() {
    let desktop = app(1, "Desktop");
    for running in [Some(42), None] {
        let change = on_apollo(&desktop, running);
        assert_eq!(change, SizeChange::KeepApp, "{running:?}");
        assert_eq!(
            change.notice(&desktop, running).as_deref(),
            Some("To get the new shape, close the app and open it again.")
        );
    }
}

#[test]
fn hosts_that_take_the_size_on_resume_keep_every_app_and_say_nothing() {
    for (host, virtual_display) in [
        (HostKind::Sunshine, true),
        (HostKind::Sunshine, false),
        (HostKind::Apollo, false),
    ] {
        for a in [app(1, "Desktop"), app(42, "Notepad")] {
            let change = SizeChange::choose(host, virtual_display, &a, Some(a.id));
            assert_eq!(change, SizeChange::Resume);
            assert_eq!(change.notice(&a, Some(a.id)), None);
        }
    }
}
