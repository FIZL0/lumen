//! On a link too slow for a moment, the IDR frame the Client asked for is lost like the frames before it. The Client
//! must ask again soon: until an IDR frame arrives the Stream shows a frozen picture (B72).

use std::time::{Duration, Instant};

use lumen_proto::video::{IDR_ASK_AGAIN, VideoConfig, VideoDepacketizer, VideoEvent};

const PACKET_SIZE: usize = 1024;

/// Packet `i` of the 10 data packets of frame `index`, which has no parity.
fn packet(index: u32, i: u32) -> Vec<u8> {
    let mut p = vec![0u8; PACKET_SIZE + 16];
    p[0] = 0x90; // RTP with the extension
    p[2..4].copy_from_slice(&((index * 10 + i) as u16).to_be_bytes());
    p[20..24].copy_from_slice(&index.to_le_bytes());
    p[24] = 1 | if i == 0 { 4 } else { 0 } | if i == 9 { 2 } else { 0 };
    p[28..32].copy_from_slice(&((10 << 22) | (i << 12)).to_le_bytes());
    p[32] = 1;
    p[35] = 1; // a predicted frame
    p
}

#[test]
fn a_lost_idr_frame_is_asked_for_again_while_no_frame_arrives_whole() {
    let mut client = VideoDepacketizer::new(VideoConfig {
        packet_size: PACKET_SIZE,
    });
    let start = Instant::now();
    let mut asked = Vec::new();
    // Three seconds at 60 fps, and one packet of every frame is lost: no frame is ever whole.
    for index in 0..180u32 {
        let now = start + index * Duration::from_micros(16_667);
        let mut out = Vec::new();
        for i in 0..9 {
            client.push_at(&packet(index, i), now, &mut out);
        }
        for event in out {
            assert!(matches!(event, VideoEvent::RequestIdr { .. }), "{event:?}");
            asked.push(now - start);
        }
    }
    let gaps: Vec<_> = asked.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(asked.len() >= 5, "asked only at {asked:?}");
    assert!(
        gaps.iter()
            .all(|g| (IDR_ASK_AGAIN..IDR_ASK_AGAIN * 2).contains(g)),
        "neither rarely nor for every frame: {gaps:?}"
    );
}

#[test]
fn an_idr_frame_asked_for_when_the_host_went_quiet_is_asked_for_again_too() {
    let mut client = VideoDepacketizer::new(VideoConfig {
        packet_size: PACKET_SIZE,
    });
    let start = Instant::now();
    let mut out = Vec::new();
    client.push_at(&packet(0, 0), start, &mut out);
    client.expire(&mut out);
    assert_eq!(out.len(), 1, "{out:?}");
    // The Host sends again, and still no frame is whole.
    client.push_at(&packet(1, 0), start + IDR_ASK_AGAIN, &mut out);
    assert_eq!(out.len(), 1, "{out:?}");
    client.push_at(&packet(2, 0), start + 2 * IDR_ASK_AGAIN, &mut out);
    assert_eq!(out.len(), 2, "{out:?}");
}
