//! Pictures of everything lumen draws over the Stream, over a white and a black desktop, on a phone held upright
//! and sideways, for a look check by eye:
//! `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib overlay_pictures -- --ignored`.

use std::time::Duration;

use egui::epaint::MarginF32;
use lumen_input::{Bindings, Key, Modifier};
use lumen_proto::server_commands::HostCommand;

use super::{combo_sheet, edge_menu, extra_keys, hint, stats};
use crate::host_combos::HostCombo;
use crate::keymap::HostKeyboard;
use crate::mobile_keys::{ExtraKey, MobileKeys};
use crate::permissions::Refused;
use crate::server_commands::HostCommands;
use crate::shell::ui::shots::{draw_as, gpu, shot_dir};
use crate::snapshot::{is_blank, write_png};
use crate::stats::{StatsLevel, StatusNotice, StreamStats};

fn host_commands(asking: Option<u8>) -> HostCommands {
    let commands = ["Lock screen", "Sleep"].iter().zip(0..);
    let mut all = HostCommands::new(
        commands
            .map(|(name, index)| HostCommand {
                index,
                name: name.to_string(),
            })
            .collect(),
    );
    all.asking = asking;
    all
}

/// One with a name, one without.
fn combos() -> Vec<HostCombo> {
    let combo = |name: &str, modifier, key| HostCombo {
        name: name.to_string(),
        modifiers: [modifier].into(),
        key: Some(key),
    };
    vec![
        combo("Show desktop", Modifier::Super, Key::D),
        combo("", Modifier::Alt, Key::F4),
    ]
}

/// The toolbar on a stand-in for the soft keyboard, `height` high.
fn toolbar(ctx: &egui::Context, latched: bool, more: bool, height: f32) {
    let mut keys = MobileKeys::new();
    keys.toggle_soft_keyboard();
    if latched {
        keys.press(ExtraKey::Ctrl, &mut HostKeyboard::default());
    }
    if more {
        keys.toggle_more();
    }
    let mut keyboard = ctx.viewport_rect();
    keyboard.min.y = keyboard.bottom() - height;
    egui::Painter::new(
        ctx.clone(),
        egui::LayerId::background(),
        ctx.viewport_rect(),
    )
    .rect_filled(keyboard, 0.0, egui::Color32::GRAY);
    extra_keys::show(
        ctx,
        &keys,
        &Bindings::default(),
        &combos(),
        height,
        &Refused::default(),
    );
}

fn stats_lines(ctx: &egui::Context, level: StatsLevel, status: &str, started: bool) {
    let stats = StreamStats {
        window: Duration::from_secs(1),
        frames_received: 60,
        frames_decoded: 60,
        rtt: Duration::from_millis(12),
        host_latency: Duration::from_micros(4200),
        decode_time: Duration::from_micros(2100),
        ..Default::default()
    };
    let codec = "1920x1080 HEVC (videotoolbox)";
    stats::show(
        ctx,
        level,
        Some(&stats),
        status,
        codec,
        20_000,
        started,
        None,
    );
}

#[test]
#[ignore = "needs a GPU; a look check by eye"]
fn overlay_pictures() {
    type Draw = fn(&egui::Context, f32);
    let states: [(&str, Draw); 13] = [
        ("toolbar-docked", |ctx, _| {
            extra_keys::show(
                ctx,
                &MobileKeys::new(),
                &Bindings::default(),
                &combos(),
                0.0,
                &Refused::default(),
            );
        }),
        ("toolbar", |ctx, h| toolbar(ctx, false, false, h)),
        ("toolbar-ctrl", |ctx, h| toolbar(ctx, true, false, h)),
        ("toolbar-more", |ctx, h| toolbar(ctx, true, true, h)),
        ("edge-menu", |ctx, _| {
            edge_menu::show(
                ctx,
                0.0,
                &combos(),
                &HostCommands::default(),
                &Refused::default(),
            );
        }),
        ("edge-menu-commands", |ctx, _| {
            edge_menu::show(
                ctx,
                0.0,
                &combos(),
                &host_commands(None),
                &Refused::default(),
            );
        }),
        ("edge-menu-asking", |ctx, _| {
            edge_menu::show(
                ctx,
                0.0,
                &combos(),
                &host_commands(Some(1)),
                &Refused::default(),
            );
        }),
        // Over the toolbar, on the soft keyboard.
        ("edge-menu-keyboard", |ctx, h| {
            toolbar(ctx, false, false, h);
            edge_menu::show(ctx, h, &combos(), &host_commands(None), &Refused::default());
        }),
        ("cheat-sheet", |ctx, _| {
            combo_sheet::show(
                ctx,
                &Bindings::default(),
                &combos(),
                &host_commands(None),
                &Refused::default(),
            );
        }),
        ("hint", |ctx, _| hint::show(ctx, "Ctrl+Alt+Shift")),
        ("stats-full", |ctx, _| {
            let codec = "1920x1080 HEVC (videotoolbox)";
            stats_lines(ctx, StatsLevel::Full, codec, true);
        }),
        ("reconnecting", |ctx, _| {
            stats_lines(
                ctx,
                StatsLevel::Off,
                StatusNotice::link_restart().text(),
                false,
            );
        }),
        ("resizing", |ctx, _| {
            stats_lines(ctx, StatsLevel::Off, "Resizing to 1280x800…", false);
        }),
    ];
    let upright = egui::vec2(393.0, 852.0);
    let insets = |side, top, bottom| MarginF32 {
        left: side,
        right: side,
        top,
        bottom,
    };
    let holds = [
        ("upright", upright, insets(0.0, 59.0, 34.0), 336.0),
        (
            "sideways",
            egui::vec2(852.0, 393.0),
            insets(59.0, 0.0, 21.0),
            209.0,
        ),
    ];
    let desktops = [
        ("white", egui::Color32::WHITE),
        ("black", egui::Color32::BLACK),
    ];
    let themes = [("light", egui::Theme::Light), ("dark", egui::Theme::Dark)];
    let gpu = gpu();
    let dir = shot_dir();
    for (state, show) in states {
        for (hold, size, insets, keyboard) in holds {
            for (desktop, colour) in desktops {
                for (theme_name, theme) in themes {
                    // Only the action sheet follows the theme.
                    if theme == egui::Theme::Dark && !state.starts_with("edge-menu") {
                        continue;
                    }
                    let frames = vec![vec![]; 5];
                    let picture = draw_as(&gpu, size, Some(insets), theme, 2.0, &frames, |ui| {
                        let ctx = ui.ctx().clone();
                        let screen = ctx.viewport_rect();
                        egui::Painter::new(ctx.clone(), egui::LayerId::background(), screen)
                            .rect_filled(screen, 0.0, colour);
                        show(&ctx, keyboard);
                    });
                    let name = format!("{state}-{hold}-{desktop}-{theme_name}");
                    assert!(!is_blank(&picture), "{name} is blank");
                    write_png(&picture, &dir.join(format!("{name}.png"))).unwrap();
                }
            }
        }
    }
}
