//! A resize or a turned phone on an Apollo Host with the Virtual display: Desktop and Apollo's built-in Virtual
//! Display app are relaunched at the new size (B113), any other app stays open (B110).

use lumen_app::launch_or_resume::HostApp;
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

/// `SizeChange::choose` with an app running of which only the id is known.
fn choose(host: HostKind, virtual_display: bool, app: &App, running: Option<u32>) -> SizeChange {
    let running = running.map(|id| HostApp { id, uuid: None });
    SizeChange::choose(host, virtual_display, app, running.as_ref())
}

fn on_apollo(app: &App, running: Option<u32>) -> SizeChange {
    choose(HostKind::Apollo, true, app, running)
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

/// Apollo's built-in Virtual Display app runs no command, so there is nothing to lose (B113). It is known by its
/// UUID: an app the person gave the same name may run something, and stays open.
#[test]
fn apollos_virtual_display_app_relaunches_like_desktop() {
    for uuid in [
        "8902CB19-674A-403D-A587-41B092E900BA",
        "8902cb19-674a-403d-a587-41b092e900ba",
    ] {
        let mut built_in = app(9, "Virtual Display");
        built_in.uuid = Some(uuid.into());
        let change = on_apollo(&built_in, Some(9));
        assert_eq!(change, SizeChange::Relaunch, "{uuid}");
        assert_eq!(change.notice(&built_in, Some(9)), None);
        assert_eq!(on_apollo(&built_in, Some(42)), SizeChange::KeepApp);
    }

    let mut same_name = app(10, "Virtual Display");
    assert_eq!(on_apollo(&same_name, Some(10)), SizeChange::KeepApp);
    same_name.uuid = Some("11111111-2222-3333-4444-555555555555".into());
    assert_eq!(on_apollo(&same_name, Some(10)), SizeChange::KeepApp);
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
            let change = choose(host, virtual_display, &a, Some(a.id));
            assert_eq!(change, SizeChange::Resume);
            assert_eq!(change.notice(&a, Some(a.id)), None);
        }
    }
}

/// Apollo makes a Virtual display for its built-in app whatever lumen's own setting says (B114). Desktop with the
/// setting off is on the Host's own display, which takes the size on `/resume`.
#[test]
fn apollos_virtual_display_app_relaunches_with_the_setting_off_too() {
    let mut built_in = app(9, "Virtual Display");
    built_in.uuid = Some("8902CB19-674A-403D-A587-41B092E900BA".into());
    let change = choose(HostKind::Apollo, false, &built_in, Some(9));
    assert_eq!(change, SizeChange::Relaunch);
    assert_eq!(change.notice(&built_in, Some(9)), None);

    // Another app runs, so what the Stream asked for says nothing about the display.
    for running in [Some(42), None] {
        let change = choose(HostKind::Apollo, false, &built_in, running);
        assert_eq!(change, SizeChange::Resume, "{running:?}");
    }
    let desktop = app(1, "Desktop");
    let change = choose(HostKind::Apollo, false, &desktop, Some(1));
    assert_eq!(change, SizeChange::Resume);
    // An app of the person's with the same name is not the built-in one.
    let same_name = app(10, "Virtual Display");
    let change = choose(HostKind::Apollo, false, &same_name, Some(10));
    assert_eq!(change, SizeChange::Resume);
}

/// Desktop is asked for with the setting off, but Apollo's built-in Virtual Display app already runs (B115): its
/// Virtual display keeps its shape on `/resume`, so the line says how to get the new one.
#[test]
fn desktop_asked_for_while_apollos_virtual_display_app_runs_shows_the_line() {
    let desktop = app(1, "Desktop");
    let while_running = |uuid: &str| {
        let running = HostApp { id: 9, uuid: Some(uuid.into()) };
        SizeChange::choose(HostKind::Apollo, false, &desktop, Some(&running))
    };
    for uuid in [
        "8902CB19-674A-403D-A587-41B092E900BA",
        "8902cb19-674a-403d-a587-41b092e900ba",
    ] {
        let change = while_running(uuid);
        assert_eq!(change, SizeChange::KeepApp, "{uuid}");
        assert_eq!(
            change.notice(&desktop, Some(9)).as_deref(),
            Some("To get the new shape, close the app and open it again.")
        );
    }
    // Nothing says that another app has a Virtual display.
    let change = while_running("11111111-2222-3333-4444-555555555555");
    assert_eq!(change, SizeChange::Resume);
}
