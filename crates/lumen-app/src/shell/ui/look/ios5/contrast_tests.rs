//! The phone's greyed-out blue button (Pair, with no address typed) can be read in light and dark.

use super::super::mac2012::contrast_tests::{LEAST, least_contrast};
use super::{Gloss, glossy, of};

#[test]
fn a_greyed_out_blue_glossy_button_can_be_read_in_light_and_dark() {
    let mut pale = Vec::new();
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let ground = of(theme == egui::Theme::Dark).ground();
        let least = least_contrast(theme, ground, |ui| {
            glossy(ui, "Pair", Gloss::Blue);
        });
        eprintln!("{theme:?}: {least:.2}:1");
        if least < LEAST {
            pale.push(format!("{theme:?} {least:.2}:1"));
        }
    }
    assert!(pale.is_empty(), "less than {LEAST}:1: {pale:?}");
}
