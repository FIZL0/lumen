//! The Host list screen, a grouped list (concept K3, option B) under a nav bar that stays put: My computers (the
//! paired Hosts), then Found nearby (the rest), Look again and Add by address. The bar's gear opens the Settings
//! screen and its + the Add a computer sheet. While lumen searches, nothing moves: saved Hosts have a spinner where
//! their dot goes, and Found nearby has skeleton rows as high as what takes their place. Tapping a row does what it offers (Connect, Pair or Wake); ⋯ or a long press opens
//! its details: the addresses, its own Virtual display choice, Wake and Forget.
//!
//! That is the phone's screen. A computer's window has a source list instead, at every size ([`desktop`]).

use crate::app_choice;
use crate::config::Settings;
use crate::hosts::{FORGOT_US, HostRow, WAKE_LAN_ONLY};

use super::look::{self, Icon, Mark, mac2012, motion};
use super::{settings, transition};

mod desktop;

/// What the person asked for on the Host list.
#[derive(Clone, Debug, PartialEq)]
pub enum HostsAction {
    Refresh,
    /// Pair with the Host at this address (a row's first address or a typed one).
    Pair(String),
    /// Pair with the Host at this typed address, the pairing sheet opening on Apollo's one-time PIN form.
    PairOneTimePin(String),
    /// Save a typed address without pairing yet.
    Add(String),
    Connect(String),
    Forget(String),
    /// Send Wake to the offline Host of this row (its `uniqueid`, else its first address).
    Wake(String),
    /// Read the app list of the paired Host with this key, for its details' App row.
    ListApps(String),
    SettingsChanged,
}

/// Which screen shows: the list, or the Settings screen opened from its gear.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    List,
    Settings,
}

/// The sheet over the list, if one is open.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Sheet {
    /// Add a computer by its address; `focused` once its field had the keyboard handed to it.
    Add { focused: bool },
    /// One Host's details, by its row's key.
    Details(String),
    /// Whether to forget the Host with this row key, asked in the desktop's look.
    Forget(String),
}

/// State the screen keeps between frames.
#[derive(Default)]
pub struct HostsScreen {
    pub address: String,
    pub searching: bool,
    /// A search has ended since lumen started: until then a saved Host that did not answer is not called Offline.
    pub looked: bool,
    pub message: Option<String>,
    page: Page,
    sheet: Option<Sheet>,
    /// The found Hosts on the list, by their row's key, and when each came: they fade in.
    came: Vec<(String, f64)>,
    /// The app titles each Host listed last (by `uniqueid`), offered by its details' App row.
    pub apps: std::collections::BTreeMap<String, Vec<String>>,
    /// The details sheet asked its Host for the app list since it opened.
    apps_asked: bool,
    desktop: desktop::Desktop,
}

/// What the slide between the list and the Settings screen is kept under.
fn pages_id() -> egui::Id {
    egui::Id::unique("hosts-pages")
}

/// How long a found Host's row takes to fade in, in seconds.
const FADE: f64 = 0.25;
/// How many skeleton rows Found nearby shows while nothing answered.
const SKELETONS: usize = 2;

/// The height of `rows` Host rows in a group, with the lines between them.
fn rows_height(rows: usize) -> f32 {
    rows as f32 * (look::ROW_WITH_DETAIL + 1.0) - 1.0
}

/// A row's key for actions: its `uniqueid`, else its first address.
fn row_key(row: &HostRow) -> String {
    if row.unique_id.is_empty() {
        row.addresses.first().cloned().unwrap_or_default()
    } else {
        row.unique_id.clone()
    }
}

/// A row's name: a typed address that has not answered yet has none, and shows its address.
fn row_name(row: &HostRow) -> &str {
    if row.name.is_empty() {
        row.addresses.first().map(String::as_str).unwrap_or("?")
    } else {
        &row.name
    }
}

/// How lumen reaches a Host, in plain words.
fn route_text(route: &str) -> &str {
    match route {
        "LAN" => "Local network",
        "added" => "Added by address",
        other => other,
    }
}

/// The one plain line under a row's name: how it is reached, or why it cannot be. No address: that is in the
/// details. `unknown`: the first search still runs and this Host has not answered.
fn row_detail(row: &HostRow, unknown: bool) -> String {
    if unknown {
        return "Looking…".to_string();
    }
    if !row.online {
        return if row.offers_wake() {
            "Offline · can be woken".to_string()
        } else {
            "Offline".to_string()
        };
    }
    if row.forgot_us {
        return "No longer knows this device".to_string();
    }
    let route = route_text(row.route);
    if row.busy {
        format!("{route} · streaming to someone")
    } else {
        route.to_string()
    }
}

/// What a tap on the row does, if anything: Connect a paired online Host, Pair an unpaired online one, Wake an
/// offline one with a saved MAC. Otherwise the tap opens the details. A paired Host the first search has not heard
/// from yet (`unknown`) may well be on: Connect tries it.
fn row_tap(row: &HostRow, unknown: bool) -> Option<HostsAction> {
    if unknown {
        row.paired.then(|| HostsAction::Connect(row_key(row)))
    } else if row.offers_wake() {
        Some(HostsAction::Wake(row_key(row)))
    } else if !row.online {
        None
    } else if row.paired {
        Some(HostsAction::Connect(row_key(row)))
    } else {
        row.addresses.first().map(|a| HostsAction::Pair(a.clone()))
    }
}

impl HostsScreen {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        rows: &[HostRow],
        settings: &mut Settings,
    ) -> Option<HostsAction> {
        if mac2012::fits(ui.ctx()) {
            return self.desktop(ui, rows, settings, true);
        }
        let safe = ui.max_rect();
        let page = self.page;
        let mut action = transition::pages(
            ui,
            pages_id(),
            page,
            |page| *page as u8,
            |ui, page, live| match page {
                Page::List => {
                    look::apply(ui);
                    self.list(ui, rows)
                }
                Page::Settings if live => {
                    let out = settings::show(ui, settings);
                    if out.back {
                        self.page = Page::List;
                    }
                    out.changed.then_some(HostsAction::SettingsChanged)
                }
                Page::Settings => {
                    let _ = settings::show(ui, &mut settings.clone());
                    None
                }
            },
        );
        if self.page != page {
            ui.ctx().request_repaint();
        }
        if page == Page::Settings {
            return action;
        }
        let sheet_action = match self.sheet.clone() {
            None => None,
            Some(Sheet::Add { focused }) => self.add_sheet(ui, safe, focused),
            Some(Sheet::Details(key)) => self.details_sheet(ui, safe, rows, &key, settings),
            // The UI lab took its Phone layout while it was up.
            Some(Sheet::Forget(key)) => self.forget_sheet(ui, safe, rows, &key),
        };
        if sheet_action.is_some() {
            action = sheet_action;
        }
        action
    }

    /// The list alone, under the pairing sheet or while lumen connects. It takes no taps.
    pub fn show_behind(&mut self, ui: &mut egui::Ui, rows: &[HostRow], settings: &Settings) {
        let id = pages_id();
        if mac2012::fits(ui.ctx()) {
            let _ = self.desktop(ui, rows, &mut settings.clone(), false);
            return transition::shield(ui, id);
        }
        transition::pages(
            ui,
            id,
            Page::List,
            |page| *page as u8,
            |ui, _, _| {
                look::apply(ui);
                let _ = self.list(ui, rows);
            },
        );
        transition::shield(ui, id);
    }

    /// The nav bar, and the list scrolling under it.
    fn list(&mut self, ui: &mut egui::Ui, rows: &[HostRow]) -> Option<HostsAction> {
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut under_bar = ui.available_rect_before_wrap();
        under_bar.min.y += look::ios5::BAR;
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(under_bar));
        body.spacing_mut().item_spacing.y = 6.0;
        let action = self.scrolled(&mut body, rows);
        // After the list, so the bar's shadow lies on the rows that scroll under it.
        let (settings, add) = look::nav_bar(
            ui,
            "lumen",
            |ui| look::icon_button(ui, Icon::Gear, "Settings").clicked(),
            |ui| look::icon_button(ui, Icon::Plus, "Add a computer by its address").clicked(),
        );
        if settings {
            self.page = Page::Settings;
        }
        if add {
            self.sheet = Some(Sheet::Add { focused: false });
        }
        action
    }

    fn scrolled(&mut self, ui: &mut egui::Ui, rows: &[HostRow]) -> Option<HostsAction> {
        let mut action = None;
        let narrow = ui.available_width() < look::NARROW_WIDTH;
        let margin = if narrow { 10 } else { 24 };
        // A phone screen is short as well as narrow: the list scrolls, and a flick keeps going.
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: margin,
                        right: margin,
                        top: 0,
                        bottom: 24,
                    })
                    .show(ui, |ui| {
                        look::column(ui, |ui| {
                            if let Some(m) = &self.message {
                                ui.add_space(10.0);
                                look::banner(ui, m);
                            }
                            let (mine, nearby): (Vec<&HostRow>, Vec<&HostRow>) =
                                rows.iter().partition(|r| r.paired);

                            look::section(ui, "My computers");
                            look::group(ui, |g| {
                                if mine.is_empty() {
                                    let none = "None yet. Pair with one found nearby, or add one by its address.";
                                    g.custom(|ui| plain_text(ui, none));
                                }
                                for row in &mine {
                                    action = self.host_row(g, row).or(action.take());
                                }
                            });

                            look::section(ui, "Found nearby");
                            action = self.found_nearby(ui, &nearby).or(action.take());

                            ui.add_space(10.0);
                            if self.searching {
                                look::secondary_working(ui, "Look again");
                            } else if look::secondary(ui, "Look again", false).clicked() {
                                action = Some(HostsAction::Refresh);
                            }

                            ui.add_space(14.0);
                            look::group(ui, |g| {
                                if g.tap_row(
                                    Some(Icon::Plus),
                                    "Add by address",
                                    None,
                                    look::chevron,
                                )
                                .clicked()
                                {
                                    self.sheet = Some(Sheet::Add { focused: false });
                                }
                            });
                        });
                    });
            });
        action
    }

    /// The Found nearby group: its rows, then, while none of them answered, skeleton rows (searching) or plain text
    /// (nothing found) of the same height. A shorter answer keeps that height too, so what is below stays put.
    fn found_nearby(&mut self, ui: &mut egui::Ui, nearby: &[&HostRow]) -> Option<HostsAction> {
        let mut action = None;
        let now = ui.input(|i| i.time);
        self.came
            .retain(|(key, _)| nearby.iter().any(|r| row_key(r) == *key));
        let top = ui.cursor().top();
        look::group(ui, |g| {
            for row in nearby {
                let shown = self.fade(g.ui, row, now);
                let before = g.ui.opacity();
                g.ui.multiply_opacity(shown);
                action = self.host_row(g, row).or(action.take());
                g.ui.set_opacity(before);
            }
            if nearby.iter().any(|r| r.online) {
                return;
            }
            if self.searching {
                for _ in 0..SKELETONS {
                    g.skeleton();
                }
            } else {
                g.custom(|ui| {
                    ui.set_min_height(rows_height(SKELETONS));
                    plain_text(
                        ui,
                        "No computers found nearby. Check that yours is on and runs Sunshine or Apollo.",
                    );
                });
            }
        });
        let saved = nearby.iter().filter(|r| r.saved).count();
        let least = top + rows_height(saved + SKELETONS);
        ui.add_space((least - ui.min_rect().bottom()).max(0.0));
        action
    }

    /// How much of a nearby row shows at `now`, 0 to 1: one that a search found fades in, a saved one is there at
    /// once.
    fn fade(&mut self, ui: &egui::Ui, row: &HostRow, now: f64) -> f32 {
        if row.saved {
            return 1.0;
        }
        let key = row_key(row);
        let came = match self.came.iter().find(|(k, _)| *k == key) {
            Some((_, at)) => *at,
            None => {
                self.came.push((key, now));
                now
            }
        };
        let shown = ((now - came) / FADE).clamp(0.0, 1.0) as f32;
        if shown >= 1.0 || motion::reduced(ui.ctx()) {
            return 1.0;
        }
        ui.ctx().request_repaint();
        shown
    }

    /// True while the first search since lumen started runs and this Host has not answered: lumen cannot say yet
    /// whether it is on.
    fn unknown(&self, row: &HostRow) -> bool {
        self.searching && !self.looked && !row.online
    }

    /// What says at a glance whether a Host is on.
    fn mark(&self, row: &HostRow) -> Mark {
        if row.online && row.forgot_us {
            Mark::Dot(look::FORGOT_US)
        } else if row.online {
            Mark::Dot(look::ONLINE)
        } else if self.searching {
            Mark::Spinner
        } else {
            Mark::Dot(egui::Color32::GRAY)
        }
    }

    /// One Host's row. Its tap does what [`row_tap`] says; ⋯, a long press or a right click opens its details.
    fn host_row(&mut self, g: &mut look::Group<'_>, row: &HostRow) -> Option<HostsAction> {
        let unknown = self.unknown(row);
        let detail = row_detail(row, unknown);
        let mark = self.mark(row);
        let tap = row_tap(row, unknown);
        let mut more = false;
        let response = g.marked_row(
            Some(Icon::Computer),
            row_name(row),
            Some((&detail, Some(mark))),
            |ui| {
                more = look::icon_button(ui, Icon::More, "Details").clicked();
                match &tap {
                    Some(HostsAction::Wake(_)) => look::pill(ui, "Wake", false),
                    Some(HostsAction::Pair(_)) => look::pill(ui, "Pair", true),
                    Some(_) => look::chevron(ui),
                    None => {}
                }
            },
        );
        if more
            || response.secondary_clicked()
            || response.long_touched()
            || (response.clicked() && tap.is_none())
        {
            self.sheet = Some(Sheet::Details(row_key(row)));
            self.apps_asked = false;
            return None;
        }
        if response.clicked() { tap } else { None }
    }

    /// The Add a computer sheet: a nav bar with Cancel, an address field, Pair, Pair with Apollo's one-time PIN,
    /// and Save without pairing. Left with none of them (Cancel, Escape, Back, a tap beside it), it forgets the
    /// address.
    fn add_sheet(&mut self, ui: &egui::Ui, safe: egui::Rect, focused: bool) -> Option<HostsAction> {
        let id = egui::Id::unique("add-sheet");
        let ((action, cancelled), dismiss) = look::sheet(ui, id, safe, |ui| {
            let mut action = None;
            let cancelled = look::sheet_bar(ui, "Add a computer");
            ui.add_space(12.0);
            let field = look::group(ui, |g| {
                g.custom(|ui| {
                    let bold = look::ios5::font(ui.ctx(), 17.0, true);
                    ui.label(egui::RichText::new("Address").font(bold));
                    ui.add_space(6.0);
                    // The row is the field's box.
                    ui.add(
                        egui::TextEdit::singleline(&mut self.address)
                            .hint_text("e.g. 100.64.1.7")
                            .frame(egui::Frame::NONE)
                            .align(egui::Align2::LEFT_CENTER)
                            .min_size(egui::vec2(0.0, look::TARGET))
                            .desired_width(f32::INFINITY),
                    )
                })
            });
            // The field takes the keyboard once, as the sheet opens: on a phone that shows the soft keyboard. An
            // address still there (its Pair failed) is selected, so typing replaces it.
            if !focused {
                field.request_focus();
                select_all(ui.ctx(), field.id, &self.address);
                self.sheet = Some(Sheet::Add { focused: true });
            }
            let typed = !self.address.trim().is_empty();
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(4.0);
            look::note(
                ui,
                "A name, or a LAN or Tailscale address. A port is only needed if the computer doesn't use 47989.",
            );
            ui.add_space(12.0);
            if look::primary(ui, "Pair", typed).clicked() || (enter && typed) {
                action = Some(HostsAction::Pair(self.address.trim().to_string()));
            }
            ui.add_space(8.0);
            ui.add_enabled_ui(typed, |ui| {
                if look::secondary(ui, "Pair with Apollo's one-time PIN", false).clicked() {
                    action = Some(HostsAction::PairOneTimePin(self.address.trim().to_string()));
                }
                ui.add_space(8.0);
                if look::secondary(ui, "Save without pairing", false).clicked() {
                    action = Some(HostsAction::Add(self.address.trim().to_string()));
                }
            });
            (action, cancelled)
        });
        if action.is_some() {
            self.sheet = None;
        } else if cancelled || dismiss == look::Dismiss::Outside {
            self.sheet = None;
            self.address.clear();
        }
        action
    }

    /// A Host's details: how it is reached, its addresses, its own Virtual display and app choices, and Connect, Pair,
    /// Wake and Forget.
    fn details_sheet(
        &mut self,
        ui: &egui::Ui,
        safe: egui::Rect,
        rows: &[HostRow],
        key: &str,
        settings: &mut Settings,
    ) -> Option<HostsAction> {
        let Some(row) = rows.iter().find(|r| row_key(r) == key) else {
            // Forgotten, or gone from the search: nothing to show.
            self.sheet = None;
            return None;
        };
        let unknown = self.unknown(row);
        let id = egui::Id::unique("details-sheet");
        let mut close = false;
        let (action, dismiss) = look::sheet(ui, id, safe, |ui| {
            let mut action = None;
            ui.vertical_centered(|ui| {
                ui.add(
                    egui::Label::new(egui::RichText::new(row_name(row)).size(20.0).strong())
                        .truncate(),
                );
                ui.label(
                    egui::RichText::new(row_detail(row, unknown)).color(ui.visuals().weak_text_color()),
                );
            });
            ui.add_space(10.0);
            look::group(ui, |g| {
                g.setting("Found by", |ui| {
                    ui.label(route_text(row.route));
                });
                for (i, address) in row.addresses.iter().enumerate() {
                    let name = if i == 0 { "Address" } else { "" };
                    g.setting(name, |ui| {
                        ui.add(
                            // An address can be selected and copied.
                            egui::Label::new(egui::RichText::new(address).monospace())
                                .truncate()
                                .selectable(true),
                        );
                    });
                }
                if row.paired && !row.unique_id.is_empty() {
                    g.setting("Virtual display", |ui| {
                        if virtual_display_host_ui(ui, settings, row) {
                            action = Some(HostsAction::SettingsChanged);
                        }
                    });
                    let known = self.apps.get(&row.unique_id).map(Vec::as_slice);
                    g.setting("App", |ui| {
                        if app_host_ui(ui, settings, row, known) {
                            action = Some(HostsAction::SettingsChanged);
                        }
                    });
                }
            });
            ui.add_space(12.0);
            if row.forgot_us {
                look::note(ui, FORGOT_US);
                ui.add_space(8.0);
            }
            // The row's own tap, as a button.
            let tap = row_tap(row, unknown);
            let label = match &tap {
                Some(HostsAction::Wake(_)) => Some("Wake"),
                Some(HostsAction::Connect(_)) => Some("Connect"),
                Some(HostsAction::Pair(_)) => Some("Pair"),
                _ => None,
            };
            if let Some(label) = label {
                if look::primary(ui, label, true).clicked() {
                    action = tap;
                }
                if label == "Wake" {
                    look::note(ui, WAKE_LAN_ONLY);
                }
            }
            ui.add_space(8.0);
            if row.saved && look::secondary(ui, "Forget", true).clicked() {
                action = Some(HostsAction::Forget(row_key(row)));
            }
            ui.add_space(8.0);
            if look::secondary(ui, "Close", false).clicked() {
                close = true;
            }
            action
        });
        let keep_open = matches!(action, None | Some(HostsAction::SettingsChanged));
        if !keep_open || close || dismiss == look::Dismiss::Outside {
            self.sheet = None;
        }
        // Once each time the sheet opens, while it shows a paired Host that is on: what it lists now.
        let can_ask = row.paired && row.online && !row.unique_id.is_empty();
        if action.is_none() && self.sheet.is_some() && !self.apps_asked && can_ask {
            self.apps_asked = true;
            return Some(HostsAction::ListApps(row_key(row)));
        }
        action
    }
}

/// Selects all of `text` in the text field `id`, with nothing to undo from the last time it showed.
fn select_all(ctx: &egui::Context, id: egui::Id, text: &str) {
    use egui::text::{CCursor, CCursorRange};
    let mut state = egui::text_edit::TextEditState::default();
    let end = CCursor::new(text.chars().count());
    state
        .cursor
        .set_char_range(Some(CCursorRange::two(CCursor::new(0), end)));
    state.store(ctx, id);
}

/// Dimmed text in a group, where rows would be, with space above and below it: wrapped, it can be taller than a row.
fn plain_text(ui: &mut egui::Ui, text: &str) {
    let text = egui::RichText::new(text).color(ui.visuals().weak_text_color());
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(0, 10))
        .show(ui, |ui| ui.add(egui::Label::new(text).wrap()));
}

/// A paired Host's app to stream: Desktop (default), or one of the titles it listed (`known`, none until it
/// answered). True when it changed.
fn app_host_ui(
    ui: &mut egui::Ui,
    s: &mut Settings,
    host: &HostRow,
    known: Option<&[String]>,
) -> bool {
    let mut own = app_choice::saved_app(s, &host.unique_id).map(str::to_string);
    let text = app_choice::label(own.as_deref(), known);
    egui::ComboBox::from_id_salt(("app-host", &host.unique_id))
        .selected_text(text)
        .show_ui(ui, |ui| {
            let default = app_choice::default_label(known);
            ui.selectable_value(&mut own, None, &default);
            // The app the default streams is not offered twice.
            let titles = known.unwrap_or_default().iter();
            for title in titles.filter(|t| !default.starts_with(&format!("{t} ("))) {
                ui.selectable_value(&mut own, Some(title.clone()), title);
            }
        });
    app_choice::set_app(s, &host.unique_id, own)
}

/// The words for a Host's `own` Virtual display choice.
fn virtual_display_text(s: &Settings, own: Option<bool>) -> String {
    match own {
        None => format!("Default ({})", if s.virtual_display { "on" } else { "off" }),
        Some(true) => "On".to_string(),
        Some(false) => "Off".to_string(),
    }
}

/// A paired Host's own Virtual display choice: Default (the Settings screen's switch), On or Off. True when it
/// changed.
fn virtual_display_host_ui(ui: &mut egui::Ui, s: &mut Settings, host: &HostRow) -> bool {
    let mut own = s.virtual_display_hosts.get(&host.unique_id).copied();
    egui::ComboBox::from_id_salt(("virtual-display-host", &host.unique_id))
        .selected_text(virtual_display_text(s, own))
        .show_ui(ui, |ui| {
            for choice in [None, Some(true), Some(false)] {
                ui.selectable_value(&mut own, choice, virtual_display_text(s, choice));
            }
        });
    if own != s.virtual_display_hosts.get(&host.unique_id).copied() {
        s.set_virtual_display_for(&host.unique_id, own);
        return true;
    }
    false
}

#[cfg(test)]
mod add_sheet_tests;
#[cfg(test)]
mod desktop_tests;
#[cfg(test)]
mod small_window_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::ui::shots::{PHONE, assert_inside, lay_out, tap};

    pub(super) fn row(name: &str, paired: bool) -> HostRow {
        HostRow {
            name: name.into(),
            unique_id: format!("id-{name}"),
            addresses: vec!["100.101.102.103:47989".into()],
            route: "Tailscale",
            saved: true,
            paired,
            forgot_us: false,
            online: true,
            busy: false,
            mac: None,
        }
    }

    pub(super) fn sample_rows() -> Vec<HostRow> {
        vec![
            HostRow {
                route: "LAN",
                ..row("omarchy-desktop", true)
            },
            row("omarchy-corsairai", true),
            HostRow {
                online: false,
                mac: "16:00:18:77:44:06".parse().ok(),
                ..row("work-laptop", true)
            },
            HostRow {
                saved: false,
                route: "LAN",
                ..row("a-living-room-pc-with-a-very-long-hostname-indeed", false)
            },
        ]
    }

    #[test]
    fn host_list_fits_a_portrait_phone() {
        let mut screen = HostsScreen {
            searching: true,
            message: Some("Pairing failed: the Host did not answer in time".into()),
            ..Default::default()
        };
        let rows = sample_rows();
        let mut settings = Settings::default();
        let (rects, safe) = lay_out(PHONE, |ui| {
            screen.show(ui, &rows, &mut settings);
        });
        assert_eq!(safe.top(), 59.0);
        assert_inside(&rects, safe);
    }

    #[test]
    fn sheets_fit_a_portrait_phone() {
        let rows = sample_rows();
        for sheet in [
            Sheet::Add { focused: false },
            Sheet::Details("id-omarchy-desktop".into()),
            Sheet::Details("id-work-laptop".into()),
        ] {
            let mut screen = HostsScreen {
                sheet: Some(sheet.clone()),
                ..Default::default()
            };
            let mut settings = Settings::default();
            let (rects, safe) = lay_out(PHONE, |ui| {
                screen.show(ui, &rows, &mut settings);
            });
            assert_inside(&rects, safe);
        }
    }

    /// B159: on a phone's first start the text under My computers wraps to two lines, taller than a row; it keeps
    /// space to the top and bottom edges of its card, as the text under Found nearby does.
    #[test]
    fn text_in_a_card_keeps_off_its_edges() {
        crate::shell::PHONE_LAYOUT_IN_TEST.set(true);
        let ctx = egui::Context::default();
        let mut screen = HostsScreen::default();
        let mut settings = Settings::default();
        let mut shapes = Vec::new();
        for _ in 0..3 {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, PHONE)),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                screen.show(ui, &[], &mut settings);
            });
            shapes = std::mem::take(&mut out.shapes);
            out.drop_without_applying_deltas();
        }
        for start in ["None yet.", "No computers found nearby."] {
            let text = shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text().starts_with(start) => {
                        assert!(t.galley.rows.len() > 1, "{start} does not wrap");
                        Some(t.galley.rect.translate(t.pos.to_vec2()))
                    }
                    _ => None,
                })
                .expect(start);
            // The card is the smallest outline around the text's middle.
            let card = shapes
                .iter()
                .filter(|s| matches!(s.shape, egui::Shape::Path(_)))
                .map(|s| s.shape.visual_bounding_rect())
                .filter(|r| r.contains(text.center()))
                .min_by(|a, b| a.area().total_cmp(&b.area()))
                .expect("a card");
            let above = text.top() - card.top();
            let below = card.bottom() - text.bottom();
            assert!(
                above >= 8.0 && below >= 8.0,
                "{start} {above} above, {below} below"
            );
            assert!((above - below).abs() < 2.0, "{start} {above} above, {below} below");
        }
    }

    #[test]
    fn rows_say_how_a_host_is_reached_not_its_address() {
        let rows = sample_rows();
        assert_eq!(row_detail(&rows[0], false), "Local network");
        assert_eq!(row_detail(&rows[1], false), "Tailscale");
        assert_eq!(row_detail(&rows[2], false), "Offline · can be woken");
        let busy = HostRow {
            busy: true,
            ..row("x", true)
        };
        assert_eq!(row_detail(&busy, false), "Tailscale · streaming to someone");
        for r in &rows {
            assert!(!row_detail(r, false).contains("100.101"));
        }
    }

    /// Before the first search ends a paired Host may well be on: a tap tries it, and Wake is not offered.
    #[test]
    fn a_tap_during_the_first_search_connects() {
        let rows = sample_rows();
        let laptop = HostsAction::Connect("id-work-laptop".into());
        assert_eq!(row_tap(&rows[2], true), Some(laptop.clone()));
        let at = row_rects(&rows)[2];
        let at = egui::pos2(at.left() + 80.0, at.center().y);
        for (looked, want) in [
            (false, laptop),
            (true, HostsAction::Wake("id-work-laptop".into())),
        ] {
            let mut screen = HostsScreen {
                searching: true,
                looked,
                ..Default::default()
            };
            let actions = run(&mut screen, &rows, &[vec![], tap(at)]);
            assert_eq!(actions[1], Some(want), "looked: {looked}");
        }
    }

    #[test]
    fn a_found_host_fades_in_and_a_saved_one_is_there_at_once() {
        let rows = sample_rows();
        let (saved, found) = (&rows[0], &rows[3]);
        let ctx = egui::Context::default();
        let mut screen = HostsScreen::default();
        let mut shown = |row: &HostRow, now: f64| {
            let mut out = 0.0;
            ctx.run_ui(Default::default(), |ui| out = screen.fade(ui, row, now))
                .drop_without_applying_deltas();
            out
        };
        assert_eq!(shown(saved, 5.0), 1.0);
        assert_eq!(shown(found, 5.0), 0.0);
        assert_eq!(shown(found, 5.0 + FADE / 2.0), 0.5);
        assert_eq!(shown(found, 5.0 + FADE), 1.0);
        motion::set_reduced(&ctx, true);
        assert_eq!(shown(found, 5.0 + FADE / 2.0), 1.0, "less motion");
    }

    #[test]
    fn a_rows_tap_does_what_it_offers() {
        let rows = sample_rows();
        assert_eq!(
            row_tap(&rows[0], false),
            Some(HostsAction::Connect("id-omarchy-desktop".into()))
        );
        assert_eq!(
            row_tap(&rows[2], false),
            Some(HostsAction::Wake("id-work-laptop".into()))
        );
        assert_eq!(
            row_tap(&rows[3], false),
            Some(HostsAction::Pair("100.101.102.103:47989".into()))
        );
        let gone = HostRow {
            online: false,
            ..row("old", true)
        };
        assert_eq!(row_tap(&gone, false), None);
    }

    /// Runs the screen for one frame per entry of `frames` and returns the actions, and the rows' rectangles
    /// (the 60-point-high widgets, top to bottom) from the first frame.
    fn run(
        screen: &mut HostsScreen,
        rows: &[HostRow],
        frames: &[Vec<egui::Event>],
    ) -> Vec<Option<HostsAction>> {
        crate::shell::PHONE_LAYOUT_IN_TEST.set(true);
        let ctx = egui::Context::default();
        let mut settings = Settings::default();
        frames
            .iter()
            .enumerate()
            .map(|(i, events)| {
                let raw = egui::RawInput {
                    time: Some(i as f64),
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, PHONE)),
                    events: events.clone(),
                    ..Default::default()
                };
                let mut action = None;
                ctx.run_ui(raw, |ui| action = screen.show(ui, rows, &mut settings))
                    .drop_without_applying_deltas();
                action
            })
            .collect()
    }

    /// The rows' rectangles (60 points high), top to bottom, on a phone screen with no insets.
    fn row_rects(rows: &[HostRow]) -> Vec<egui::Rect> {
        crate::shell::PHONE_LAYOUT_IN_TEST.set(true);
        let ctx = egui::Context::default();
        let mut screen = HostsScreen::default();
        let mut settings = Settings::default();
        for _ in 0..2 {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, PHONE)),
                ..Default::default()
            };
            ctx.run_ui(raw, |ui| {
                screen.show(ui, rows, &mut settings);
            })
            .drop_without_applying_deltas();
        }
        let mut rects: Vec<egui::Rect> = ctx.viewport(|v| {
            v.prev_pass
                .widgets
                .layers()
                .flat_map(|(_, w)| w.iter().map(|w| w.rect))
                .filter(|r| (r.height() - 60.0).abs() < 0.5)
                .collect()
        });
        // A row's own rectangle is the widest of those at its height (its text column is one too).
        rects.sort_by(|a, b| {
            a.top()
                .total_cmp(&b.top())
                .then(a.left().total_cmp(&b.left()))
        });
        rects.dedup_by_key(|r| r.top());
        rects
    }

    #[test]
    fn tapping_a_row_connects_pairs_or_wakes() {
        let rows = sample_rows();
        let rects = row_rects(&rows);
        assert_eq!(rects.len(), 4, "{rects:?}");
        // Paired rows come first, under My computers, in the order given; then the unpaired one.
        let left = |r: egui::Rect| egui::pos2(r.left() + 80.0, r.center().y);
        for (i, want) in [
            HostsAction::Connect("id-omarchy-desktop".into()),
            HostsAction::Connect("id-omarchy-corsairai".into()),
            HostsAction::Wake("id-work-laptop".into()),
            HostsAction::Pair("100.101.102.103:47989".into()),
        ]
        .into_iter()
        .enumerate()
        {
            let mut screen = HostsScreen::default();
            let actions = run(&mut screen, &rows, &[vec![], tap(left(rects[i]))]);
            assert_eq!(actions[1], Some(want), "row {i}");
        }
    }

    #[test]
    fn more_opens_the_details_and_forget_is_there() {
        let rows = sample_rows();
        let rects = row_rects(&rows);
        // ⋯ is the rightmost 44 points of the row.
        let more = egui::pos2(rects[0].right() - 22.0, rects[0].center().y);
        let mut screen = HostsScreen::default();
        let actions = run(&mut screen, &rows, &[vec![], tap(more), vec![]]);
        // The details of a paired Host that is on ask it for its apps, once.
        assert!(rows[0].paired && rows[0].online);
        assert_eq!(
            actions[1],
            Some(HostsAction::ListApps("id-omarchy-desktop".into()))
        );
        assert_eq!(actions[2], None);
        assert_eq!(
            screen.sheet,
            Some(Sheet::Details("id-omarchy-desktop".into()))
        );
    }

    #[test]
    fn the_gear_opens_settings_and_back_returns() {
        let rows = sample_rows();
        let mut screen = HostsScreen::default();
        // The gear is the nav bar's left button: 5 points of margin, then 44.
        let gear = egui::pos2(5.0 + 22.0, 22.0);
        let back = egui::pos2(12.0 + 22.0, 4.0 + 26.0);
        run(&mut screen, &rows, &[vec![], tap(gear), vec![]]);
        assert_eq!(screen.page, Page::Settings);
        run(&mut screen, &rows, &[vec![], tap(back), vec![]]);
        assert_eq!(screen.page, Page::List);
    }

    /// B27: a Host added by one typed address and paired by another is saved twice: the added entry has no
    /// `uniqueid` yet, the paired one has it. Discovery answers on both addresses with that `uniqueid`. The list
    /// shows it once, under My computers, with Connect (not again under Found nearby with Pair).
    #[test]
    fn a_host_saved_twice_shows_once_under_my_computers() {
        use crate::config::{AppConfig, SavedHost};
        use lumen_proto::ServerInfo;
        use lumen_proto::discover::{DiscoveredHost, HostAddress, Source};

        let mut config = AppConfig::default();
        config.hosts.push(SavedHost {
            addresses: vec!["lumen-test-host:57989".into()],
            ..Default::default()
        });
        config.hosts.push(SavedHost {
            name: "lumen-test-host".into(),
            unique_id: "ID-TEST".into(),
            addresses: vec!["192.168.1.20:57989".into()],
            paired: true,
            mac: None,
        });
        let address = |a: &str| HostAddress {
            address: a.into(),
            port: 57989,
            source: Source::Manual,
            label: None,
        };
        let discovered = [DiscoveredHost {
            unique_id: "ID-TEST".into(),
            info: ServerInfo {
                hostname: "lumen-test-host".into(),
                unique_id: "ID-TEST".into(),
                ..Default::default()
            },
            addresses: vec![address("lumen-test-host"), address("192.168.1.20")],
        }];
        let rows = crate::hosts::merge_hosts(&config, &discovered);
        // The list puts paired rows under My computers and the rest under Found nearby.
        assert!(rows.iter().all(|r| r.paired), "a row under Found nearby: {rows:?}");
        let rects = row_rects(&rows);
        assert_eq!(rects.len(), 1, "the Host shows {} times", rects.len());
        let left = egui::pos2(rects[0].left() + 80.0, rects[0].center().y);
        let mut screen = HostsScreen::default();
        let actions = run(&mut screen, &rows, &[vec![], tap(left)]);
        assert_eq!(actions[1], Some(HostsAction::Connect("ID-TEST".into())));
    }
}

/// Pictures of the Host list, its sheets and the Settings screen, drawn offscreen with egui-wgpu, for a look
/// check by eye: `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib host_list_pictures -- --ignored`.
/// Ignored in the gate: it needs a GPU.
#[cfg(test)]
mod shot {
    use super::tests::sample_rows;
    use super::*;
    use crate::shell::ui::shots::{PHONE, draw, gpu, shot_dir};
    use crate::snapshot::{is_blank, write_png};

    #[test]
    #[ignore = "needs a GPU; a look check by eye"]
    fn host_list_pictures() {
        let dir = shot_dir();
        let gpu = gpu();
        let rows = sample_rows();
        for (name, size) in [("desktop", egui::vec2(1000.0, 760.0)), ("phone", PHONE)] {
            let screens = [
                ("list", None, Page::List, true),
                ("list-idle", None, Page::List, false),
                ("first-start", None, Page::List, false),
                ("add", Some(Sheet::Add { focused: true }), Page::List, false),
                (
                    "details",
                    Some(Sheet::Details("id-work-laptop".into())),
                    Page::List,
                    false,
                ),
                ("settings", None, Page::Settings, false),
            ];
            for (what, sheet, page, searching) in screens {
                let mut screen = HostsScreen {
                    searching,
                    sheet,
                    page,
                    message: (what == "list").then(|| "Paired with omarchy-corsairai".into()),
                    ..Default::default()
                };
                let mut settings = Settings::default();
                let rows: &[HostRow] = if what == "first-start" { &[] } else { &rows };
                let picture = draw(&gpu, size, &[vec![], vec![], vec![]], |ui| {
                    screen.show(ui, rows, &mut settings);
                });
                assert!(!is_blank(&picture), "{name} {what} is blank");
                let path = dir.join(format!("hosts-{name}-{what}.png"));
                write_png(&picture, &path).unwrap();
                eprintln!("wrote {}", path.display());
            }
        }
    }
}
