//! The next display Key combo: the display after the current one in a synthetic Host display list (a
//! Foundation-Sunshine `/displays` reply), and the launch request that asks the Host for it.

use lumen_app::hosts::Connected;
use lumen_app::session::{StreamRequest, launch_request, next_display};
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

#[test]
fn cycles_through_the_physical_displays() {
    let displays = parse_displays(DISPLAYS).unwrap();
    assert_eq!(ids(&displays), ["{left}", "{middle}", "{right}"]);
    // No display picked yet: the Host streams its primary, so the next is the one after it.
    assert_eq!(next_display(&displays, None).unwrap().id, "{right}");
    assert_eq!(
        next_display(&displays, Some("{right}")).unwrap().id,
        "{left}"
    );
    assert_eq!(
        next_display(&displays, Some("{left}")).unwrap().id,
        "{middle}"
    );
    // A picked display that is gone: start at the top.
    assert_eq!(
        next_display(&displays, Some("{unplugged}")).unwrap().id,
        "{left}"
    );
}

#[test]
fn nothing_to_switch_to_with_one_display_or_none() {
    let one = &parse_displays(DISPLAYS).unwrap()[1..2];
    assert!(next_display(one, None).is_none());
    assert!(next_display(one, Some("{middle}")).is_none());
    assert!(next_display(&[], None).is_none());
    assert!(next_display(&[], Some("{middle}")).is_none());
}

/// Foundation-Sunshine leaves the display it streams out of its list: with two displays, the listed one is the
/// other one.
#[test]
fn switches_between_two_displays_when_the_streamed_one_is_not_listed() {
    let displays = parse_displays(DISPLAYS).unwrap();
    let (left, primary) = (&displays[..1], &displays[1..2]);
    // Nothing picked yet: the Host streams its primary, which is the one missing.
    assert_eq!(next_display(left, None).unwrap().id, "{left}");
    assert_eq!(next_display(primary, Some("{left}")).unwrap().id, "{middle}");
    assert_eq!(next_display(left, Some("{middle}")).unwrap().id, "{left}");
}

#[test]
fn no_primary_flag_starts_after_the_first() {
    let displays = vec![
        HostDisplay {
            id: "a".into(),
            name: "A".into(),
            primary: false,
        },
        HostDisplay {
            id: "b".into(),
            name: "B".into(),
            primary: false,
        },
    ];
    assert_eq!(next_display(&displays, None).unwrap().id, "b");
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
    let next = next_display(&displays, request.display.as_deref()).unwrap();
    request.display = Some(next.id.clone());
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
