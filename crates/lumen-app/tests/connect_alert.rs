//! B122: the alert of a failed connect says in plain words what is wrong and what to do; the log keeps the technical
//! reason (`connect_failed` in src/shell/host_list.rs).

use lumen_app::shell::connecting::Connect;
use lumen_app::shell::phone_shots::{moving_context, painted};
use lumen_proto::http::{HostClient, HostError, UniqueId};
use lumen_proto::rtsp::{RtspError, VideoCodec};

/// Every text of the alert for a connect that failed with `why`.
fn alert(why: &str) -> Vec<String> {
    let ctx = moving_context();
    let mut connect = Connect::new("id-studio".into(), "studio".into());
    connect.fail(why.into());
    let mut texts = Vec::new();
    for i in 0..4 {
        let raw = egui::RawInput {
            time: Some(f64::from(i)),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(390.0, 844.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            connect.show(ui);
        });
        std::mem::take(&mut out.textures_delta).clear();
        texts = painted(&out).into_iter().map(|(text, _)| text).collect();
    }
    assert!(texts.iter().any(|t| t == "Cannot Connect to studio"), "{texts:?}");
    texts
}

fn assert_says(why: &str, plain: &str) {
    let texts = alert(why);
    assert!(texts.iter().any(|t| t == plain), "{why:?} gave {texts:?}");
    assert!(!texts.iter().any(|t| t.contains(why)), "{texts:?}");
}

const UNREACHABLE: &str = "Cannot reach the computer. Check that it is on and connected to the network, and that \
    Sunshine or Apollo is running on it.";

/// The reason comes from a real request, so a change of its words shows here.
#[tokio::test]
async fn a_stopped_computer_is_one_to_check() {
    assert!(lumen_app::install_tls_provider());
    // Takes each connection and closes it, as Docker's port did for the stopped Test host.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let closing = tokio::spawn(async move {
        loop {
            drop(listener.accept().await);
        }
    });
    let client = HostClient::new("127.0.0.1", port, UniqueId::random()).unwrap();
    let hung_up = client.server_info_http().await.unwrap_err();
    closing.abort();
    let _ = closing.await;
    let refused = client.server_info_http().await.unwrap_err();
    let silent = HostError::Timeout(std::time::Duration::from_secs(5));
    for error in [hung_up, refused, silent] {
        assert_says(&format!("127.0.0.1:{port}: {error}"), UNREACHABLE);
    }
}

#[test]
fn a_codec_the_computer_lacks_is_one_to_change_in_settings() {
    for (codec, name) in [(VideoCodec::Hevc, "HEVC"), (VideoCodec::Av1, "AV1")] {
        assert_says(
            &format!("RTSP: {}", RtspError::CodecUnsupported(codec)),
            &format!("The computer does not offer {name}. Set Codec to Auto in Settings."),
        );
    }
}

/// "Check that it is on" would be wrong for these: the computer answered.
#[test]
fn other_reasons_stay_as_they_are() {
    let refused = HostError::Status { code: 503, message: "Failed to start the encoder".into() };
    let impostor = HostError::Transport("invalid peer certificate: UnknownIssuer".into());
    let slow = HostError::Timeout(lumen_proto::http::LAUNCH_TIMEOUT);
    for why in [
        format!("launch: {refused}"),
        format!("resume: {slow}"),
        format!("192.168.1.7:47989: {impostor}"),
    ] {
        assert!(alert(&why).contains(&why));
    }
}
