//! The next display Key combo: the display after the current one in a synthetic Host display list (a
//! Foundation-Sunshine `/displays` reply), and the launch request that asks the Host for it.

use lumen_app::host_displays::HostDisplays;
use lumen_app::hosts::Connected;
use lumen_app::session::{StreamRequest, launch_request};
use lumen_crypto::AesKey;
use lumen_proto::displays::{HostDisplay, parse_displays};
use lumen_proto::http::App;
use lumen_proto::{HostClient, ServerInfo, UniqueId};

const DISPLAYS: &str = r#"{"status_code":200,"status_message":"OK","displays":[
    {"display_name":"\\\\.\\DISPLAY1","friendly_name":"Left","device_id":"{left}","is_primary":false},
    {"display_name":"\\\\.\\DISPLAY2","friendly_name":"Middle","device_id":"{middle}","is_primary":true},
    {"display_name":"ZakoHDR","friendly_name":"Zako HDR","device_id":"{vdd}","is_virtual":true},
    {"display_name":"\\\\.\\DISPLAY3","friendly_name":"Right","device_id":"{right}","is_primary":false}
]}"#;

fn ids(displays: &[HostDisplay]) -> Vec<&str> {
    displays.iter().map(|d| d.id.as_str()).collect()
}

/// `displays` as Foundation-Sunshine lists them while it streams the display `streamed`.
fn without(displays: &[HostDisplay], streamed: &str) -> Vec<HostDisplay> {
    displays.iter().filter(|d| d.id != streamed).cloned().collect()
}

fn next_id(displays: &mut HostDisplays, listed: &[HostDisplay]) -> Option<String> {
    displays.next(listed).map(|d| d.id)
}

/// The displays shown over `presses` of the Key combo, from `streamed` on, on a Host that leaves the streamed one out.
fn round(displays: &mut HostDisplays, all: &[HostDisplay], streamed: &str, presses: usize) -> Vec<String> {
    let mut shown = vec![streamed.to_string()];
    for _ in 0..presses {
        let listed = without(all, shown.last().unwrap());
        shown.push(next_id(displays, &listed).unwrap());
    }
    shown
}

#[test]
fn cycles_through_the_physical_displays() {
    let all = parse_displays(DISPLAYS).unwrap();
    assert_eq!(ids(&all), ["{left}", "{middle}", "{right}"]);
    let mut displays = HostDisplays::default();
    assert_eq!(displays.current(), None);
    // No display picked yet: the Host streams its primary, so the next is the one after it.
    for next in ["{right}", "{left}", "{middle}"] {
        assert_eq!(next_id(&mut displays, &all).unwrap(), next);
        assert_eq!(displays.current(), Some(next));
    }
}

#[test]
fn nothing_to_switch_to_with_one_display_or_none() {
    let one = &parse_displays(DISPLAYS).unwrap()[1..2];
    for before in [&[][..], one] {
        // Listed or not while it is streamed.
        for listed in [&[][..], one] {
            let mut displays = HostDisplays::default();
            displays.listed_before_stream(before);
            assert_eq!(displays.next(listed), None);
            assert_eq!(displays.current(), None);
        }
    }
}

/// Foundation-Sunshine leaves the display it streams out of its list. With two displays, the listed one is the
/// other one, also when the Host gave no list before the Stream.
#[test]
fn switches_between_two_displays_when_the_streamed_one_is_not_listed() {
    let all = &parse_displays(DISPLAYS).unwrap()[..2];
    for before in [&[][..], all] {
        let mut displays = HostDisplays::default();
        displays.listed_before_stream(before);
        let shown = round(&mut displays, all, "{middle}", 3);
        assert_eq!(shown, ["{middle}", "{left}", "{middle}", "{left}"]);
    }
}

/// The same with three displays: every one comes round in the Host's order, whichever one the Host starts with
/// (its primary, or the one it is set to stream).
#[test]
fn goes_round_three_displays_when_the_streamed_one_is_not_listed() {
    let all = parse_displays(DISPLAYS).unwrap();
    for (start, shown) in [
        ("{left}", ["{left}", "{middle}", "{right}", "{left}", "{middle}"]),
        ("{middle}", ["{middle}", "{right}", "{left}", "{middle}", "{right}"]),
        ("{right}", ["{right}", "{left}", "{middle}", "{right}", "{left}"]),
    ] {
        let mut displays = HostDisplays::default();
        displays.listed_before_stream(&all);
        assert_eq!(round(&mut displays, &all, start, 4), shown);
    }
}

/// Without a list from before the Stream, the place of the hidden display is learned from the later lists.
#[test]
fn reaches_all_three_displays_without_a_list_from_before_the_stream() {
    let all = parse_displays(DISPLAYS).unwrap();
    for start in ["{left}", "{middle}", "{right}"] {
        let mut shown = round(&mut HostDisplays::default(), &all, start, 5)[3..].to_vec();
        shown.sort();
        assert_eq!(shown, ["{left}", "{middle}", "{right}"], "from {start}");
    }
}

#[test]
fn skips_a_display_that_is_gone_and_adds_a_new_one() {
    let all = parse_displays(DISPLAYS).unwrap();
    let mut displays = HostDisplays::default();
    displays.listed_before_stream(&all[..2]);
    // Right was plugged in since.
    assert_eq!(round(&mut displays, &all, "{middle}", 2), ["{middle}", "{right}", "{left}"]);
    // Middle was unplugged.
    let two = without(&all, "{middle}");
    assert_eq!(round(&mut displays, &two, "{left}", 2), ["{left}", "{right}", "{left}"]);
    // And is back.
    assert_eq!(round(&mut displays, &all, "{left}", 2), ["{left}", "{middle}", "{right}"]);
}

/// Foundation-Sunshine repeats its answer for 3 s, so quick presses get the list from before the switch.
#[test]
fn a_repeated_answer_still_leads_on() {
    let all = parse_displays(DISPLAYS).unwrap();
    for (all, then) in [(&all[..2], ["{left}", "{middle}"]), (&all[..], ["{right}", "{left}"])] {
        let mut displays = HostDisplays::default();
        displays.listed_before_stream(all);
        let listed = without(all, "{left}");
        assert_eq!(next_id(&mut displays, &listed).unwrap(), "{middle}");
        for next in then {
            assert_eq!(next_id(&mut displays, &listed).unwrap(), next);
        }
    }
}

#[test]
fn a_late_list_from_before_the_stream_changes_no_pick() {
    let all = parse_displays(DISPLAYS).unwrap();
    let mut displays = HostDisplays::default();
    assert_eq!(next_id(&mut displays, &all[..1]).unwrap(), "{left}");
    displays.listed_before_stream(&all[1..]);
    assert_eq!(displays.current(), Some("{left}"));
    assert_eq!(next_id(&mut displays, &all).unwrap(), "{middle}");
}

#[test]
fn no_primary_flag_starts_after_the_first() {
    let mut all = parse_displays(DISPLAYS).unwrap();
    all.iter_mut().for_each(|d| d.primary = false);
    assert_eq!(next_id(&mut HostDisplays::default(), &all).unwrap(), "{middle}");
}

#[test]
fn launch_request_asks_for_the_next_display() {
    assert!(lumen_app::install_tls_provider());
    let info = ServerInfo::parse(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><root status_code=\"200\"><hostname>h</hostname>\
         <appversion>7.1.431.-1</appversion><uniqueid>u</uniqueid></root>",
    )
    .unwrap();
    let connected = Connected {
        client: HostClient::new("127.0.0.1", 47989, UniqueId::random()).unwrap(),
        info,
        ip: [127, 0, 0, 1].into(),
        refused_444: Default::default(),
        unseen_app: Default::default(),
        froze_before: Default::default(),
    };
    let app = App {
        id: 1,
        title: "Desktop".into(),
        hdr_supported: false,
        uuid: None,
        idx: None,
    };
    let mut request = StreamRequest {
        connected,
        app,
        width: 1920,
        height: 1080,
        fps: 60,
        bitrate_kbps: 20_000,
        codec: lumen_app::config::CodecChoice::Auto,
        chroma: lumen_app::config::ChromaChoice::Auto,
        virtual_display: false,
        audio: true,
        display: None,
    };
    let key = || AesKey::from_bytes([7; 16]);

    // Before any switch the Host picks the display.
    assert_eq!(launch_request(&request, key(), 3).display_name, None);

    let displays = parse_displays(DISPLAYS).unwrap();
    request.display = next_id(&mut HostDisplays::default(), &displays);
    let launch = launch_request(&request, key(), 3);
    assert_eq!(launch.display_name.as_deref(), Some("{right}"));
    assert_eq!(
        (launch.app_id, launch.width, launch.height, launch.fps),
        (1, 1920, 1080, 60)
    );
    assert_eq!(launch.virtual_display, None);
}

#[test]
fn an_error_reply_means_no_display_list_but_no_answer_does_not() {
    use lumen_app::session::no_display_list;
    use lumen_proto::HostError;
    assert!(no_display_list(&HostError::Http(404)));
    assert!(no_display_list(&HostError::Status {
        code: 404,
        message: "Not Found".into()
    }));
    assert!(no_display_list(&parse_displays("<root/>").unwrap_err()));
    assert!(!no_display_list(&HostError::Timeout(
        std::time::Duration::from_secs(5)
    )));
    assert!(!no_display_list(&HostError::Transport("refused".into())));
}
