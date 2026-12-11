//! The pairing screen: the PIN lumen chose, shown big, for the person to type on the Host.

/// Draws the screen; true when the person pressed Cancel.
pub fn show(ui: &mut egui::Ui, host: &str, pin: &str) -> bool {
    let mut cancel = false;
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.2);
        ui.heading(format!("Pairing with {host}"));
        ui.add_space(12.0);
        ui.label("On the Host, open its web page (Sunshine or Apollo), go to PIN and type:");
        ui.add_space(16.0);
        ui.label(egui::RichText::new(pin).size(96.0).monospace().strong());
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Waiting for the Host…");
        });
        ui.add_space(16.0);
        cancel = ui.button("Cancel").clicked();
    });
    cancel
}
