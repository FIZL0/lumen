//! Which Host addresses count as remote, and the video packet size a Stream to each asks for.

use std::net::IpAddr;

use lumen_app::config::{ChromaChoice, CodecChoice};
use lumen_app::hosts::Connected;
use lumen_app::session::{StreamRequest, stream_config};
use lumen_proto::http::App;
use lumen_proto::rtsp::{EncryptionFlags, VideoCodec, announced_packet_size};
use lumen_proto::{HostClient, ServerInfo, UniqueId};

fn request(ip: IpAddr) -> StreamRequest {
    assert!(lumen_app::install_tls_provider());
    let info = ServerInfo::parse(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><root status_code=\"200\"><hostname>h</hostname>\
         <appversion>7.1.431.-1</appversion><uniqueid>u</uniqueid></root>",
    )
    .unwrap();
    StreamRequest {
        connected: Connected {
            client: HostClient::new("127.0.0.1", 47989, UniqueId::random()).unwrap(),
            info,
            ip,
            refused_444: Default::default(),
            unseen_app: Default::default(),
            froze_before: Default::default(),
        },
        app: App {
            id: 1,
            title: "Desktop".into(),
            hdr_supported: false,
            uuid: None,
            idx: None,
        },
        width: 1920,
        height: 1080,
        fps: 60,
        bitrate_kbps: 20_000,
        codec: CodecChoice::Auto,
        chroma: ChromaChoice::Auto,
        virtual_display: false,
        audio: true,
        display: None,
    }
}

/// The video packet size asked for (without video encryption) from a Host at each address.
#[track_caller]
fn assert_packet_size(addresses: &[&str], size: u32) {
    for address in addresses {
        let request = request(address.parse().unwrap());
        let config = stream_config(&request, VideoCodec::H264, ChromaChoice::Auto);
        let announced = announced_packet_size(&config, EncryptionFlags(0));
        assert_eq!(announced, size, "{address}");
    }
}

#[test]
fn tailnet_addresses_get_small_packets() {
    assert_packet_size(
        &[
            "100.64.0.0",
            "100.101.102.103",
            "100.127.255.255",
            "::ffff:100.101.102.103",
            "fd7a:115c:a1e0::1",
            "fd7a:115c:a1e0:ffff::1",
        ],
        1024,
    );
}

#[test]
fn public_addresses_get_small_packets() {
    assert_packet_size(
        &[
            "8.8.8.8",
            // Just outside 100.64.0.0/10 and 172.16.0.0/12.
            "100.63.255.255",
            "100.128.0.0",
            "172.32.0.1",
            "2606:4700:4700::1111",
        ],
        1024,
    );
}

#[test]
fn lan_addresses_keep_full_packets() {
    assert_packet_size(
        &[
            "10.0.0.5",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.20",
            "::ffff:192.168.1.20",
            "169.254.10.1",
            "fe80::1",
            // Unique local addresses next to Tailscale's range.
            "fd12:3456:789a::1",
            "fd7a:115c:a1e1::1",
        ],
        1392,
    );
}

#[test]
fn this_machine_keeps_full_packets() {
    assert_packet_size(&["127.0.0.1", "::1"], 1392);
}
