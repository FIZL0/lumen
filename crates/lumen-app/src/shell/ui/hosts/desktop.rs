//! The Host list in the desktop's look (concept K4, option A): a source list with the Hosts and the settings on the
//! left, and on the right the chosen Host's details with Connect, or the chosen settings. A double click on a Host
//! does what its button does. Add a computer and Forget are sheets that drop from the toolbar. It has nothing to
//! pick or start an app with: the person only connects to a Host.
//!
//! In a smaller window the source list narrows, and then it takes turns with the pane: a click on a row shows the
//! pane, and the toolbar's ‹ List goes back.

use egui::{Align, Layout, Rect, Ui, pos2, vec2};

use super::*;
use crate::shell::ui::host_combos;
use crate::shell::ui::look::mac2012::{self as mac, Kind, Picture};
use crate::shell::ui::settings::desktop::{self as panes, Section};

/// What the pane shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// The Host whose row has this key.
    Host(String),
    Settings(Section),
}

/// What the desktop's Host list keeps between frames.
#[derive(Default)]
pub(super) struct Desktop {
    /// What the person chose in the source list: nothing yet, and the first Host shows.
    pub(super) chosen: Option<Place>,
    /// What is typed in Search computers.
    pub(super) search: String,
    /// The arrow keys chose a row: the source list scrolls to it.
    scroll: bool,
    /// Where only one of the two fits, the pane shows and not the source list.
    shows_pane: bool,
    /// The click that put the pane where the source list was: the Host's row key, and when. A second click soon
    /// after makes it a double click on that row.
    opened: Option<(String, f64)>,
}

/// Where the parts of the window are. There is no `side` or no `pane` where only one of the two fits.
struct Parts {
    bar: Rect,
    side: Option<Rect>,
    pane: Option<Rect>,
    status: Rect,
}

fn parts(screen: Rect, shows_pane: bool) -> Parts {
    let top = screen.top() + mac::TOOLBAR;
    let bottom = (screen.bottom() - mac::STATUS).max(top);
    let middle = Rect::from_min_max(pos2(screen.left(), top), pos2(screen.right(), bottom));
    let (side, pane) = match mac::side_width(screen.width()) {
        Some(width) => {
            let (side, pane) = middle.split_left_right_at_x(screen.left() + width);
            (Some(side), Some(pane))
        }
        None if shows_pane => (None, Some(middle)),
        None => (Some(middle), None),
    };
    Parts {
        bar: Rect::from_min_max(screen.min, pos2(screen.right(), top)),
        side,
        pane,
        status: Rect::from_min_size(pos2(screen.left(), bottom), vec2(screen.width(), mac::STATUS)),
    }
}

/// Whether the row's name or one of its addresses has the words typed in Search computers.
fn matches(row: &HostRow, search: &str) -> bool {
    let search = search.trim().to_lowercase();
    let has = |text: &str| text.to_lowercase().contains(&search);
    has(row_name(row)) || row.addresses.iter().any(|a| has(a))
}

/// "3 computers, 1 found nearby". A saved address that does not answer is not found.
fn count_text(rows: &[HostRow]) -> String {
    let mine = rows.iter().filter(|r| r.paired).count();
    let nearby = rows.iter().filter(|r| !r.paired && r.online).count();
    let computers = if mine == 1 { "computer" } else { "computers" };
    format!("{mine} {computers}, {nearby} found nearby")
}

/// The line under the chosen Host's name.
fn pane_detail(row: &HostRow, unknown: bool) -> String {
    let detail = row_detail(row, unknown);
    if row.paired {
        format!("Paired · {detail}")
    } else if row.forgot_us {
        detail
    } else {
        format!("Not paired · {detail}")
    }
}

/// The button that does what [`row_tap`] says.
fn tap_label(tap: Option<&HostsAction>) -> &'static str {
    match tap {
        Some(HostsAction::Wake(_)) => "Wake",
        Some(HostsAction::Pair(_)) => "Pair",
        _ => "Connect",
    }
}

fn search_id() -> egui::Id {
    egui::Id::unique("hosts-search")
}

impl Desktop {
    /// The person chose `place`, to see it.
    pub(super) fn choose(&mut self, place: Place) {
        self.chosen = Some(place);
        self.shows_pane = true;
    }

    /// The chosen Host is gone: where the pane shows alone, the source list comes back, and not another Host.
    fn leave_if_gone(&mut self, rows: &[HostRow]) {
        if let Some(Place::Host(key)) = &self.chosen
            && !rows.iter().any(|r| row_key(r) == *key)
        {
            self.shows_pane = false;
        }
    }
}

impl HostsScreen {
    /// The whole screen, and the sheet over it. Not `live`, it lies under something else: it takes nothing.
    pub(super) fn desktop(
        &mut self,
        ui: &mut Ui,
        rows: &[HostRow],
        settings: &mut Settings,
        live: bool,
    ) -> Option<HostsAction> {
        self.from_phone_layout();
        let screen = ui.ctx().viewport_rect();
        let mut root = mac::part(ui, screen, Layout::top_down(Align::Min));
        mac::style(&mut root);
        let ui = &mut root;
        self.desktop.leave_if_gone(rows);
        let at = parts(screen, self.desktop.shows_pane);
        if live && self.sheet.is_none() {
            self.arrow_keys(ui.ctx(), rows);
        }
        let place = self.place(rows);
        let row = match &place {
            Some(Place::Host(key)) => rows.iter().find(|r| row_key(r) == *key),
            _ => None,
        };
        mac::paint_split(ui, at.side, at.pane);
        let mut action = None;
        if let Some(side) = at.side {
            action = self.source_list(ui, side, rows, place.as_ref(), at.pane.is_none());
        }
        if let Some(pane) = at.pane {
            let alone = live && self.sheet.is_none();
            let shown = self.pane(ui, pane, place.as_ref(), row, settings, alone);
            action = action.or(shown);
            action = self.second_click(ui, pane, rows).or(action);
        }
        action = self.toolbar(ui, &at, row).or(action);
        action = self.status_bar(ui, at.status, rows, row).or(action);
        if !live {
            return None;
        }
        let over = match self.sheet.clone() {
            Some(Sheet::Add { focused }) => self.desktop_add_sheet(ui, screen, focused),
            Some(Sheet::Forget(key)) => self.forget_sheet(ui, screen, rows, &key),
            Some(Sheet::Details(_)) | None => None,
        };
        over.or(action)
    }

    /// The UI lab had its Phone layout, with the phone's screens: what was open there is chosen here.
    fn from_phone_layout(&mut self) {
        if let Some(Sheet::Details(key)) = &self.sheet {
            self.desktop.choose(Place::Host(key.clone()));
            self.sheet = None;
        }
        if self.page == Page::Settings {
            self.desktop.choose(Place::Settings(Section::Stream));
            self.page = Page::List;
        }
    }

    /// What the pane shows: what the person chose, or the first Host while that is nothing or gone.
    fn place(&self, rows: &[HostRow]) -> Option<Place> {
        match &self.desktop.chosen {
            Some(Place::Settings(section)) => Some(Place::Settings(*section)),
            Some(Place::Host(key)) if rows.iter().any(|r| row_key(r) == *key) => {
                Some(Place::Host(key.clone()))
            }
            _ => {
                let first = rows.iter().find(|r| r.paired).or(rows.first());
                first.map(|r| Place::Host(row_key(r)))
            }
        }
    }

    /// The Hosts the source list shows, top to bottom: the paired ones, then the rest.
    fn listed<'a>(&self, rows: &'a [HostRow]) -> (Vec<&'a HostRow>, Vec<&'a HostRow>) {
        let found = rows.iter().filter(|r| matches(r, &self.desktop.search));
        found.partition(|r| r.paired)
    }

    /// The up and down arrows go through the source list, unless something else has the keyboard.
    fn arrow_keys(&mut self, ctx: &egui::Context, rows: &[HostRow]) {
        let step = ctx.input(|i| {
            let pressed = |key| i.num_presses(key) as isize;
            pressed(egui::Key::ArrowDown) - pressed(egui::Key::ArrowUp)
        });
        if step == 0 || ctx.memory(|m| m.focused()).is_some() || egui::Popup::is_any_open(ctx) {
            return;
        }
        let (mine, nearby) = self.listed(rows);
        let hosts = mine.into_iter().chain(nearby).map(|r| Place::Host(row_key(r)));
        let all: Vec<Place> = hosts.chain(Section::ALL.map(Place::Settings)).collect();
        let now = self.place(rows);
        let at = all.iter().position(|p| Some(p) == now.as_ref());
        let next = at.map_or(0, |at| at.saturating_add_signed(step).min(all.len() - 1));
        self.desktop.chosen = Some(all[next].clone());
        // Beside the source list the pane shows it, and still does once only one of the two fits. The list alone
        // stays, for the next press.
        self.desktop.shows_pane |= mac::side_width(ctx.viewport_rect().width()).is_some();
        self.desktop.scroll = true;
        host_combos::set_open(ctx, None);
    }

    /// The rest of a double click whose first click put the pane where the source list was. The pane takes no click
    /// until it can no longer come.
    fn second_click(&mut self, ui: &Ui, pane: Rect, rows: &[HostRow]) -> Option<HostsAction> {
        let (key, when) = self.desktop.opened.clone()?;
        let wait = ui.ctx().options(|o| o.input_options.max_double_click_delay);
        let left = when + wait - ui.input(|i| i.time);
        if left <= 0.0 {
            self.desktop.opened = None;
            return None;
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
        let over = ui.interact(pane, egui::Id::unique("hosts-second-click"), egui::Sense::click());
        if !over.double_clicked() {
            return None;
        }
        self.desktop.opened = None;
        let row = rows.iter().find(|r| row_key(r) == key)?;
        row_tap(row, self.unknown(row))
    }

    fn toolbar(&mut self, ui: &mut Ui, at: &Parts, row: Option<&HostRow>) -> Option<HostsAction> {
        let bar = at.bar;
        mac::paint_bar(ui, bar, true);
        let mut action = None;
        let inside = bar.shrink2(vec2(10.0, 0.0));
        let mut left = mac::part(ui, inside, Layout::left_to_right(Align::Center));
        if at.side.is_none() {
            let back = mac::button(&mut left, "‹ List", Kind::Plain);
            if back.on_hover_text("Back to the computers and settings").clicked() {
                self.desktop.shows_pane = false;
            }
        }
        let plus = Picture::Kit(Icon::Plus);
        if mac::picture_button(&mut left, plus, "Add a computer by its address").clicked() {
            self.sheet = Some(Sheet::Add { focused: false });
        }
        if mac::picture_button(&mut left, Picture::Kit(Icon::Gear), "Settings").clicked() {
            self.desktop.choose(Place::Settings(Section::Stream));
            host_combos::set_open(ui.ctx(), None);
        }
        let wake = row.and_then(|r| row_tap(r, self.unknown(r)));
        let wake = wake.filter(|tap| matches!(tap, HostsAction::Wake(_)));
        left.add_enabled_ui(wake.is_some(), |ui| {
            let button = mac::button(ui, "Wake", Kind::Plain);
            if button.on_hover_text(WAKE_LAN_ONLY).clicked() {
                action = wake;
            }
        });
        let mut free = egui::Rangef::new(left.min_rect().right(), bar.right());
        // It searches the source list.
        let room = inside.right() - free.min - 8.0;
        if at.side.is_some() && let Some(width) = mac::search_width(room) {
            let mut right = mac::part(ui, inside, Layout::right_to_left(Align::Center));
            let search = &mut self.desktop.search;
            mac::search_field(&mut right, search_id(), search, "Search computers", width);
            free.max = inside.right() - width;
        }
        mac::bar_title(ui, bar, free, "lumen");
        action
    }

    /// My computers, Found nearby, and the settings. `alone`, without the pane beside it, it also has the message.
    fn source_list(
        &mut self,
        ui: &mut Ui,
        side: Rect,
        rows: &[HostRow],
        place: Option<&Place>,
        alone: bool,
    ) -> Option<HostsAction> {
        let mut action = None;
        // Not over the line at its right edge.
        let inside = Rect::from_min_max(side.min, side.max - vec2(1.0, 0.0));
        let mut ui = mac::part(ui, inside, Layout::top_down(Align::Min));
        ui.spacing_mut().item_spacing.y = 0.0;
        let (mine, nearby) = self.listed(rows);
        let searched = !self.desktop.search.trim().is_empty();
        egui::ScrollArea::vertical()
            .id_salt("source-list")
            .auto_shrink(false)
            .show(&mut ui, |ui| {
                if let Some(message) = self.message.as_ref().filter(|_| alone) {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| look::banner(ui, message));
                }
                mac::side_head(ui, "MY COMPUTERS");
                if mine.is_empty() {
                    mac::side_text(ui, if searched { "No match" } else { "None yet" });
                }
                for row in mine {
                    action = self.side_host(ui, row, place, alone).or(action.take());
                }
                mac::side_head(ui, "FOUND NEARBY");
                let top = ui.cursor().top();
                let now = ui.input(|i| i.time);
                self.came
                    .retain(|(key, _)| rows.iter().any(|r| !r.paired && row_key(r) == *key));
                for row in &nearby {
                    let shown = self.fade(ui, row, now);
                    let before = ui.opacity();
                    ui.multiply_opacity(shown);
                    action = self.side_host(ui, row, place, alone).or(action.take());
                    ui.set_opacity(before);
                }
                if searched {
                    if nearby.is_empty() {
                        mac::side_text(ui, "No match");
                    }
                } else if !nearby.iter().any(|r| r.online) {
                    if self.searching {
                        for _ in 0..SKELETONS {
                            mac::side_skeleton(ui);
                        }
                    } else {
                        mac::side_text(ui, "None found");
                    }
                }
                // As on the phone, a shorter answer keeps the height, so the settings stay where they are.
                let saved = nearby.iter().filter(|r| r.saved).count();
                let least = top + (saved + SKELETONS) as f32 * mac::SIDE_ROW;
                ui.add_space((least - ui.min_rect().bottom()).max(0.0));
                mac::side_head(ui, "SETTINGS");
                for section in Section::ALL {
                    let chosen = place == Some(&Place::Settings(section));
                    let row = mac::side_row(ui, None, section.title(), None, chosen);
                    if chosen && std::mem::take(&mut self.desktop.scroll) {
                        row.scroll_to_me(None);
                    }
                    if row.clicked() {
                        self.desktop.choose(Place::Settings(section));
                        host_combos::set_open(ui.ctx(), None);
                    }
                }
                ui.add_space(8.0);
            });
        action
    }

    /// One Host in the source list. A click shows it in the pane, a double click does what its button does.
    /// `alone`, the pane then takes the source list's place.
    fn side_host(
        &mut self,
        ui: &mut Ui,
        row: &HostRow,
        place: Option<&Place>,
        alone: bool,
    ) -> Option<HostsAction> {
        let unknown = self.unknown(row);
        let tap = row_tap(row, unknown);
        let badge = match &tap {
            Some(HostsAction::Wake(_)) => Some("Wake"),
            Some(HostsAction::Pair(_)) => Some("Pair"),
            _ => None,
        };
        let here = Place::Host(row_key(row));
        let chosen = place == Some(&here);
        let response = mac::side_row(ui, Some(self.mark(row)), row_name(row), badge, chosen);
        if chosen && std::mem::take(&mut self.desktop.scroll) {
            response.scroll_to_me(None);
        }
        if response.clicked() || response.secondary_clicked() {
            self.desktop.choose(here);
            if alone && response.clicked() && !response.double_clicked() {
                self.desktop.opened = Some((row_key(row), ui.input(|i| i.time)));
            }
        }
        if response.double_clicked() { tap } else { None }
    }

    fn pane(
        &mut self,
        ui: &mut Ui,
        pane: Rect,
        place: Option<&Place>,
        row: Option<&HostRow>,
        settings: &mut Settings,
        live: bool,
    ) -> Option<HostsAction> {
        let mut action = None;
        let mut ui = mac::part(ui, pane, Layout::top_down(Align::Min));
        // Each place is scrolled to by itself.
        let salt = match place {
            Some(Place::Host(key)) => key.clone(),
            Some(Place::Settings(section)) => {
                let combos = host_combos::open(ui.ctx()).map(|page| page.title());
                format!("{section:?} {combos:?}")
            }
            None => String::new(),
        };
        let narrow = pane.width() < mac::PANE_CONTENT + 2.0 * mac::PANE_PAD;
        let pad = if narrow { mac::PANE_PAD_NARROW } else { mac::PANE_PAD };
        // No narrower than its controls: then it scrolls sideways too.
        let sideways = pane.width() < mac::PANE_CONTENT + 2.0 * pad;
        egui::ScrollArea::new([sideways, true])
            .id_salt(("pane", salt))
            .auto_shrink(false)
            .show(&mut ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::same(pad as i8))
                    .show(ui, |ui| {
                        if sideways {
                            ui.set_max_width(mac::PANE_CONTENT);
                        } else if place.is_some() {
                            ui.set_max_width(ui.available_width().min(640.0));
                        }
                        if let Some(message) = &self.message {
                            look::banner(ui, message);
                            ui.add_space(12.0);
                        }
                        match (place, row) {
                            (Some(Place::Settings(section)), _) => {
                                if panes::pane(ui, *section, settings, live) {
                                    action = Some(HostsAction::SettingsChanged);
                                }
                            }
                            (_, Some(row)) => action = self.host_pane(ui, row, settings),
                            _ => self.nothing_pane(ui),
                        }
                    });
            });
        action
    }

    /// There is no Host at all.
    fn nothing_pane(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            mac::monitor(ui, false);
            ui.add_space(12.0);
            if self.searching {
                ui.heading("Looking for computers…");
            } else {
                ui.heading("No computers yet");
            }
            ui.add_space(4.0);
            ui.weak("Yours shows here once it is on and runs Sunshine or Apollo.");
            ui.add_space(12.0);
            if mac::button(ui, "Add by address…", Kind::Plain).clicked() {
                self.sheet = Some(Sheet::Add { focused: false });
            }
        });
    }

    /// The chosen Host: Connect (or Pair, or Wake), how it is reached, and its own Virtual display choice.
    fn host_pane(&mut self, ui: &mut Ui, row: &HostRow, settings: &mut Settings) -> Option<HostsAction> {
        let mut action = None;
        let unknown = self.unknown(row);
        let tap = row_tap(row, unknown);
        // In a narrow pane the words get what the space and the button can spare.
        let narrow = ui.available_width() < 400.0;
        let (space, least) = if narrow { (10.0, 72.0) } else { (18.0, 96.0) };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space;
            mac::monitor(ui, row.online);
            let size = vec2(ui.available_width(), 54.0);
            ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
                let label = tap_label(tap.as_ref());
                ui.add_enabled_ui(tap.is_some(), |ui| {
                    if mac::button_at_least(ui, label, Kind::Round, least).clicked() {
                        action = tap.clone();
                    }
                });
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.add_space(5.0);
                    ui.add(egui::Label::new(egui::RichText::new(row_name(row)).heading()).truncate());
                    let detail = egui::RichText::new(pane_detail(row, unknown)).weak();
                    ui.add(egui::Label::new(detail).truncate());
                });
            });
        });
        ui.add_space(8.0);
        mac::rule(ui);
        ui.add_space(8.0);
        if row.forgot_us {
            mac::form_note(ui, FORGOT_US);
        }
        if matches!(tap, Some(HostsAction::Wake(_))) {
            mac::form_note(ui, WAKE_LAN_ONLY);
        }
        mac::form_row(ui, "Found by", |ui| ui.label(route_text(row.route)));
        for (i, address) in row.addresses.iter().enumerate() {
            mac::form_row(ui, if i == 0 { "Address" } else { "" }, |ui| {
                // An address can be selected and copied.
                let address = egui::RichText::new(address).monospace();
                ui.add(egui::Label::new(address).truncate().selectable(true));
            });
        }
        if row.paired && !row.unique_id.is_empty() {
            let id = &row.unique_id;
            let mut own = settings.virtual_display_hosts.get(id).copied();
            let before = own;
            mac::form_row(ui, "Virtual display", |ui| {
                let all = [None, Some(true), Some(false)];
                let text = |own| virtual_display_text(settings, own);
                mac::popup(ui, &format!("virtual-display {id}"), &mut own, &all, text);
            });
            if own != before {
                settings.set_virtual_display_for(id, own);
                action = Some(HostsAction::SettingsChanged);
            }
            // An App choice made on the phone's screens still counts here, so it is not kept quiet.
            if let Some(app) = app_choice::saved_app(settings, id).map(str::to_string) {
                mac::form_row(ui, "Streams", |ui| {
                    if mac::button(ui, "Use Desktop", Kind::Plain).clicked()
                        && app_choice::set_app(settings, id, None)
                    {
                        action = Some(HostsAction::SettingsChanged);
                    }
                    ui.add(egui::Label::new(app).truncate());
                });
            }
        }
        if row.saved {
            ui.add_space(12.0);
            mac::form_row(ui, "", |ui| {
                if mac::button(ui, "Forget…", Kind::Danger).clicked() {
                    self.sheet = Some(Sheet::Forget(row_key(row)));
                }
            });
        }
        action
    }

    fn status_bar(
        &mut self,
        ui: &mut Ui,
        status: Rect,
        rows: &[HostRow],
        row: Option<&HostRow>,
    ) -> Option<HostsAction> {
        let mut action = None;
        mac::paint_bar(ui, status, false);
        let inside = status.shrink2(vec2(8.0, 2.0));
        let mut right = mac::part(ui, inside, Layout::right_to_left(Align::Center));
        right.add_enabled_ui(!self.searching, |ui| {
            if mac::button(ui, "Look again", Kind::Plain).clicked() {
                action = Some(HostsAction::Refresh);
            }
        });
        // The counts are cut short before they reach it.
        let mut inside = inside;
        inside.max.x = (right.min_rect().left() - 8.0).max(inside.left());
        let mut left = mac::part(ui, inside, Layout::left_to_right(Align::Center));
        left.spacing_mut().item_spacing.x = 4.0;
        if mac::picture_button(&mut left, Picture::Kit(Icon::Plus), "Add by address").clicked() {
            self.sheet = Some(Sheet::Add { focused: false });
        }
        let saved = row.filter(|r| r.saved);
        left.add_enabled_ui(saved.is_some(), |ui| {
            let minus = mac::picture_button(ui, Picture::Minus, "Forget this computer");
            if let Some(row) = saved.filter(|_| minus.clicked()) {
                self.sheet = Some(Sheet::Forget(row_key(row)));
            }
        });
        left.add_space(6.0);
        let mut words = count_text(rows);
        if self.searching {
            words += " · Looking…";
        }
        left.add(egui::Label::new(egui::RichText::new(words).small()).truncate());
        action
    }

    /// Add a computer: its address, Pair, Pair with Apollo's one-time PIN, and Save without pairing.
    fn desktop_add_sheet(&mut self, ui: &Ui, safe: Rect, focused: bool) -> Option<HostsAction> {
        let id = egui::Id::unique("add-sheet");
        let ((action, cancelled), dismiss) = look::sheet(ui, id, safe, |ui| {
            let mut action = None;
            mac::sheet_title(ui, "Add a computer");
            ui.add_space(6.0);
            let edit = egui::TextEdit::singleline(&mut self.address).hint_text("e.g. 100.64.1.7");
            let field = mac::text_field(ui, edit);
            if !focused {
                field.request_focus();
                select_all(ui.ctx(), field.id, &self.address);
                self.sheet = Some(Sheet::Add { focused: true });
            }
            let address = self.address.trim().to_string();
            let typed = !address.is_empty();
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let note = "A name, or a LAN or Tailscale address. A port is only needed if the computer doesn't use 47989.";
            ui.add(egui::Label::new(egui::RichText::new(note).small().weak()).wrap());
            ui.add_space(4.0);
            ui.add_enabled_ui(typed, |ui| {
                if mac::button(ui, "Pair with Apollo's one-time PIN…", Kind::Plain).clicked() {
                    action = Some(HostsAction::PairOneTimePin(address.clone()));
                }
            });
            let cancelled = mac::sheet_buttons(ui, |ui| {
                ui.add_enabled_ui(typed, |ui| {
                    if mac::button_at_least(ui, "Pair", Kind::Aqua, 80.0).clicked() || (enter && typed) {
                        action = Some(HostsAction::Pair(address.clone()));
                    }
                });
                let cancelled = mac::button_at_least(ui, "Cancel", Kind::Plain, 80.0).clicked();
                ui.add_enabled_ui(typed, |ui| {
                    if mac::button(ui, "Save without pairing", Kind::Plain).clicked() {
                        action = Some(HostsAction::Add(address.clone()));
                    }
                });
                cancelled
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

    /// Asks before a Host is forgotten: the − is a small button, and pairing again needs somebody at the Host.
    pub(super) fn forget_sheet(
        &mut self,
        ui: &Ui,
        safe: Rect,
        rows: &[HostRow],
        key: &str,
    ) -> Option<HostsAction> {
        let Some(row) = rows.iter().find(|r| row_key(r) == key) else {
            self.sheet = None;
            return None;
        };
        let id = egui::Id::unique("forget-sheet");
        let (answer, dismiss) = look::sheet(ui, id, safe, |ui| {
            mac::sheet_title(ui, &format!("Forget {}?", row_name(row)));
            ui.add_space(4.0);
            let note = if row.paired {
                "lumen takes it off My computers. To connect to it again you pair with it again."
            } else {
                "lumen no longer keeps its address."
            };
            ui.add(egui::Label::new(note).wrap());
            mac::sheet_buttons(ui, |ui| {
                let forget = mac::button_at_least(ui, "Forget", Kind::Danger, 80.0).clicked();
                let cancel = mac::button_at_least(ui, "Cancel", Kind::Plain, 80.0).clicked();
                (forget || cancel).then_some(forget)
            })
        });
        if answer.is_some() || dismiss == look::Dismiss::Outside {
            self.sheet = None;
        }
        (answer == Some(true)).then(|| HostsAction::Forget(key.to_string()))
    }
}
