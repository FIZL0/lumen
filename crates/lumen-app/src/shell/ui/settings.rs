//! The Settings screen: every setting on a screen of its own, in groups (Display, Quality, Input, Sound and
//! clipboard, Finding computers), opened from the gear on the Host list (docs/ux.md; concept K3, option B).
//! A Host's own Virtual display choice lives in that Host's details sheet, not here.

use crate::config::{ChromaChoice, CodecChoice, Settings};
use crate::frame_rate::FrameRateChoice;
use crate::more_settings::{GrabChoice, PrefixChoice, ScalingChoice, TouchChoice};
use crate::portrait::PortraitChoice;
use crate::resolution::ResolutionChoice;
use crate::shell::soft_keys::PHONE;

use super::look;

/// What the person did on the Settings screen this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettingsOutcome {
    /// A setting changed: save them.
    pub changed: bool,
    /// Back to the Host list.
    pub back: bool,
}

const FIXED_SIZES: [(u32, u32); 4] = [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)];

/// The words for a Resolution choice.
fn resolution_text(r: ResolutionChoice) -> String {
    match r {
        ResolutionChoice::FollowWindow if PHONE => "Fit this screen".to_string(),
        ResolutionChoice::FollowWindow => "Fit the window".to_string(),
        ResolutionChoice::Fixed { width, height } => format!("{width}x{height}"),
    }
}

fn codec_text(c: CodecChoice) -> &'static str {
    match c {
        CodecChoice::Auto => "Auto",
        CodecChoice::H264 => "H.264",
        CodecChoice::Hevc => "HEVC",
        CodecChoice::Av1 => "AV1",
    }
}

fn chroma_text(c: ChromaChoice) -> &'static str {
    match c {
        ChromaChoice::Auto => "4:4:4 when able",
        ChromaChoice::Yuv420 => "4:2:0 only",
    }
}

/// A drop-down of `choices` on the right of a setting's row.
fn pick<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id: &str,
    value: &mut T,
    choices: &[T],
    text: impl Fn(T) -> String,
) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(text(*value))
        .show_ui(ui, |ui| {
            for &c in choices {
                ui.selectable_value(value, c, text(c));
            }
        });
}

/// Draws the Settings screen. Its own scroll area: on a phone the groups are taller than the screen.
pub fn show(ui: &mut egui::Ui, s: &mut Settings) -> SettingsOutcome {
    let mut out = SettingsOutcome::default();
    look::apply(ui);
    if look::back_pressed(ui.ctx()) {
        out.back = true;
    }
    let narrow = ui.available_width() < look::NARROW_WIDTH;
    let margin = if narrow { 12 } else { 24 };
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(margin, 4))
        .show(ui, |ui| {
            look::column(ui, |ui| {
                if look::back_bar(ui, "Settings") {
                    out.back = true;
                }
            });
        });
    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Frame::new()
            .inner_margin(egui::Margin {
                left: margin,
                right: margin,
                top: 0,
                bottom: 24,
            })
            .show(ui, |ui| {
                look::column(ui, |ui| out.changed = groups(ui, s));
            });
    });
    out
}

/// The groups of settings. True when one changed.
fn groups(ui: &mut egui::Ui, s: &mut Settings) -> bool {
    let before = s.clone();

    look::section(ui, "Display");
    look::group(ui, |g| {
        g.setting("Resolution", |ui| {
            let mut choices = vec![ResolutionChoice::FollowWindow];
            choices.extend(
                FIXED_SIZES
                    .iter()
                    .map(|&(width, height)| ResolutionChoice::Fixed { width, height }),
            );
            pick(
                ui,
                "resolution",
                &mut s.resolution,
                &choices,
                resolution_text,
            );
        });
        g.setting("Portrait", |ui| {
            pick(ui, "portrait", &mut s.portrait, &PortraitChoice::ALL, |c| {
                c.label().to_string()
            });
        });
        g.setting("Frame rate", |ui| {
            pick(
                ui,
                "fps",
                &mut s.fps,
                FrameRateChoice::SHOWN,
                FrameRateChoice::label,
            );
        });
        g.setting("Scaling", |ui| {
            pick(ui, "scaling", &mut s.scaling, &ScalingChoice::ALL, |c| {
                c.label().to_string()
            });
        });
        g.toggle("Virtual display", &mut s.virtual_display);
    });
    look::note(
        ui,
        "Virtual display asks Apollo for a display sized to the Stream. Each computer can keep its own choice, \
         in its details on the list.",
    );

    look::section(ui, "Quality");
    look::group(ui, |g| {
        g.setting("Codec", |ui| {
            let all = [
                CodecChoice::Auto,
                CodecChoice::H264,
                CodecChoice::Hevc,
                CodecChoice::Av1,
            ];
            pick(ui, "codec", &mut s.codec, &all, |c| {
                codec_text(c).to_string()
            });
        });
        g.setting("Colour", |ui| {
            let all = [ChromaChoice::Auto, ChromaChoice::Yuv420];
            pick(ui, "chroma", &mut s.chroma, &all, |c| {
                chroma_text(c).to_string()
            });
        });
        let mut auto = s.bitrate_kbps == 0;
        if g.toggle("Automatic bitrate", &mut auto) {
            s.bitrate_kbps = if auto { 0 } else { 20_000 };
        }
        if !auto {
            g.custom(|ui| {
                // Room on the right for the value ("150000 kbps").
                ui.spacing_mut().slider_width = (ui.available_width() - 140.0).max(80.0);
                ui.add(
                    egui::Slider::new(&mut s.bitrate_kbps, 2_000..=150_000)
                        .suffix(" kbps")
                        .logarithmic(true),
                );
            });
        }
    });
    look::note(
        ui,
        "4:4:4 keeps coloured text sharp when the Host and this device can; 4:2:0 needs less bitrate.",
    );

    look::section(ui, "Input");
    look::group(ui, |g| {
        g.setting("Touch", |ui| {
            pick(ui, "touch", &mut s.touch, &TouchChoice::ALL, |c| {
                c.label().to_string()
            });
        });
        // Phones have no Input grab: the keyboard and touch already go to the Stream.
        if !PHONE {
            g.setting("Input grab", |ui| {
                pick(ui, "grab", &mut s.input_grab, &GrabChoice::ALL, |c| {
                    c.label().to_string()
                });
            });
        }
        g.setting("Key combo prefix", |ui| {
            let mut all = vec![None];
            all.extend(PrefixChoice::ALL.map(Some));
            pick(ui, "combo-prefix", &mut s.combo_prefix, &all, |p| match p {
                None => "As in input.toml".to_string(),
                Some(p) => p.label(),
            });
        });
    });

    look::section(ui, "Sound and clipboard");
    look::group(ui, |g| {
        g.toggle("Play sound", &mut s.audio);
        g.toggle("Clipboard sync", &mut s.clipboard_sync);
    });
    look::note(
        ui,
        "Clipboard sync keeps copied text the same here and on an Apollo Host; Sunshine has no clipboard.",
    );

    look::section(ui, "Finding computers");
    look::group(ui, |g| {
        g.toggle("Local network", &mut s.discover_lan);
        g.toggle("Tailscale", &mut s.discover_tailscale);
    });

    *s != before
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::ui::shots::{PHONE as PHONE_SIZE, assert_inside, lay_out};

    #[test]
    fn settings_screen_fits_a_portrait_phone() {
        let mut settings = Settings {
            bitrate_kbps: 20_000,
            ..Settings::default()
        };
        let (rects, safe) = lay_out(PHONE_SIZE, |ui| {
            show(ui, &mut settings);
        });
        // The groups are taller than a phone screen and scroll: everything is inside the safe area's width
        // and below its top.
        let below_top = egui::Rect::from_min_max(safe.min, egui::pos2(safe.max.x, f32::INFINITY));
        assert_inside(&rects, below_top);
    }

    #[test]
    fn every_row_is_a_touch_target() {
        let mut settings = Settings::default();
        let (rects, _) = lay_out(PHONE_SIZE, |ui| {
            show(ui, &mut settings);
        });
        // The switches are 44 points high.
        let switches = rects
            .iter()
            .filter(|r| (r.width() - 56.0).abs() < 0.5)
            .count();
        assert!(switches >= 4, "{switches} switches");
        assert!(
            rects
                .iter()
                .filter(|r| (r.width() - 56.0).abs() < 0.5)
                .all(|r| r.height() >= look::TARGET - 0.5)
        );
    }

    #[test]
    fn escape_goes_back() {
        let ctx = egui::Context::default();
        let mut settings = Settings::default();
        let mut back = false;
        let raw = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        ctx.run_ui(raw, |ui| back = show(ui, &mut settings).back)
            .drop_without_applying_deltas();
        assert!(back);
    }
}
