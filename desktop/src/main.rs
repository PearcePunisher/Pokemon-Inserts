#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dex;
mod pdf;
mod pipeline;
mod render;
mod scrape;
mod sort;
mod text;

use eframe::egui::{self, Color32, RichText, TextureHandle, TextureOptions};
use pdf::{Mark, Mode};
use pipeline::{ImageCache, Job, Msg, Notifier};
use render::{Frame, RenderSettings, SetLabel, Style};
use scrape::{Card, CardSet, SetInfo};
use sort::{SortBy, SortOptions};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

const PREVIEW_SCALE: f32 = 0.8;
/// Render scale for the small inserts shown in the page preview.
const THUMB_SCALE: f32 = 0.3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Insert,
    Page,
}

enum SetList {
    Loading,
    Ready(Vec<SetInfo>),
    Failed(String),
}

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Pokémon Inserts")
            .with_inner_size([1120.0, 800.0])
            .with_min_inner_size([900.0, 640.0]),
        ..Default::default()
    };
    // Optional: `pokemon-inserts <set url>` adds and loads that URL.
    let initial_url = std::env::args().nth(1);
    eframe::run_native(
        "Pokémon Inserts",
        options,
        Box::new(move |cc| {
            let mut app = App::new(&cc.egui_ctx);
            if let Some(url) = initial_url {
                app.urls.push(url);
                app.start_load();
            }
            Ok(Box::new(app))
        }),
    )
}

struct App {
    set_list: SetList,
    /// Selected set codes from the Limitless set list.
    selected: BTreeSet<String>,
    picker_open: bool,
    picker_filter: String,
    /// Extra Limitless URLs (sets or searches).
    urls: Vec<String>,
    url_input: String,

    loaded: Vec<CardSet>,
    /// The selection (set codes, URLs) behind `loaded`; compared with the
    /// current selection to catch edits made after loading.
    loaded_sources: Option<(BTreeSet<String>, Vec<String>)>,
    requested_sources: Option<(BTreeSet<String>, Vec<String>)>,
    /// Cards from all loaded sets, in print order.
    cards: Vec<Card>,
    loading_set: bool,
    sort: SortOptions,

    settings: RenderSettings,
    options: pdf::Options,
    save_pngs: bool,
    out_root: PathBuf,

    view: View,
    page_index: usize,
    thumbs: HashMap<String, TextureHandle>,
    thumbs_key: Option<(RenderSettings, Frame)>,

    preview_index: usize,
    preview_tex: Option<TextureHandle>,
    preview_key: Option<(String, RenderSettings, Frame)>,
    art_fetching: HashSet<String>,
    art_failed: HashSet<String>,
    cache: ImageCache,

    generating: bool,
    progress: (usize, usize),
    log: Vec<(String, bool)>,
    last_pdfs: Vec<PathBuf>,
    /// Show the "export finished" dialog.
    done_dialog: bool,

    rx: Receiver<Msg>,
    notifier: Notifier,
}

impl App {
    fn new(ctx: &egui::Context) -> Self {
        let (tx, rx) = channel();
        let out_root = dirs::document_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Pokemon Inserts");
        let notifier = Notifier::new(tx, ctx.clone());
        pipeline::load_set_list(notifier.clone());
        Self {
            set_list: SetList::Loading,
            selected: BTreeSet::new(),
            picker_open: false,
            picker_filter: String::new(),
            urls: Vec::new(),
            url_input: String::new(),
            loaded: Vec::new(),
            loaded_sources: None,
            requested_sources: None,
            cards: Vec::new(),
            loading_set: false,
            sort: SortOptions::default(),
            settings: RenderSettings::default(),
            options: pdf::Options::default(),
            save_pngs: false,
            out_root,
            view: View::Insert,
            page_index: 0,
            thumbs: HashMap::new(),
            thumbs_key: None,
            preview_index: 0,
            preview_tex: None,
            preview_key: None,
            art_fetching: HashSet::new(),
            art_failed: HashSet::new(),
            cache: Default::default(),
            generating: false,
            progress: (0, 0),
            log: Vec::new(),
            last_pdfs: Vec::new(),
            done_dialog: false,
            rx,
            notifier,
        }
    }

    fn busy(&self) -> bool {
        self.loading_set || self.generating
    }

    /// True when the set selection was edited after the cards were loaded,
    /// so what's previewed/exported no longer matches the chips at the top.
    fn sources_changed(&self) -> bool {
        match &self.loaded_sources {
            Some((sel, urls)) => *sel != self.selected || *urls != self.urls,
            None => false,
        }
    }

    fn revert_sources(&mut self) {
        if let Some((sel, urls)) = self.loaded_sources.clone() {
            self.selected = sel;
            self.urls = urls;
        }
    }

    fn log(&mut self, msg: impl Into<String>, is_error: bool) {
        self.log.push((msg.into(), is_error));
    }

    fn frame(&self) -> Frame {
        if self.options.print_shop() {
            Frame::Bleed
        } else {
            Frame::Rounded
        }
    }

    fn set_infos(&self) -> &[SetInfo] {
        match &self.set_list {
            SetList::Ready(v) => v,
            _ => &[],
        }
    }

    fn set_name(&self, code: &str) -> String {
        self.set_infos().iter().find(|s| s.code == code).map(|s| s.name.clone()).unwrap_or_else(|| code.to_string())
    }

    /// Folder/file stem for the loaded collection, e.g. "DLR" or "DLR+PFL".
    fn job_name(&self) -> String {
        let codes: Vec<&str> = self.loaded.iter().map(|s| s.code.as_str()).collect();
        match codes.len() {
            0 => "inserts".into(),
            1..=4 => codes.join("+"),
            n => format!("Collection-{n}-sets"),
        }
    }

    fn job_title(&self) -> String {
        let titles: Vec<&str> = self.loaded.iter().map(|s| s.title.as_str()).collect();
        match titles.len() {
            0 => String::new(),
            1..=3 => titles.join(" + "),
            n => format!("{} + {} more sets", titles[..2].join(" + "), n - 2),
        }
    }

    fn geometry(&self) -> pdf::Geometry {
        pdf::geometry(&self.options)
    }

    fn pages(&self) -> Vec<Vec<Option<usize>>> {
        let per_page = self.geometry().per_page();
        pdf::layout(self.cards.len(), per_page, self.options.duplex(), self.options.stacked())
    }

    fn start_load(&mut self) {
        if self.busy() {
            return;
        }
        let pending = self.url_input.trim().to_string();
        if !pending.is_empty() {
            self.add_url(pending);
        }
        let mut urls: Vec<String> = self.set_infos().iter().filter(|s| self.selected.contains(&s.code)).map(|s| s.url()).collect();
        urls.extend(self.urls.iter().cloned());
        if urls.is_empty() {
            self.log("Choose at least one set (or add a Limitless URL) first.", true);
            return;
        }
        let info: HashMap<String, (u32, String)> =
            self.set_infos().iter().map(|s| (s.code.clone(), (s.release, s.name.clone()))).collect();
        self.requested_sources = Some((self.selected.clone(), self.urls.clone()));
        self.loading_set = true;
        self.log(format!("Loading {} source{}…", urls.len(), if urls.len() == 1 { "" } else { "s" }), false);
        pipeline::load_sets(urls, info, self.notifier.clone());
    }

    fn add_url(&mut self, url: String) {
        if !self.urls.contains(&url) {
            self.urls.push(url);
        }
        self.url_input.clear();
    }

    fn resort(&mut self) {
        let current = self.cards.get(self.preview_index).map(Card::key);
        sort::sort_cards(&mut self.cards, self.sort);
        self.preview_index = current
            .and_then(|k| self.cards.iter().position(|c| c.key() == k))
            .unwrap_or(0);
    }

    fn start_generate(&mut self) {
        if self.cards.is_empty() || self.sources_changed() {
            return;
        }
        self.generating = true;
        self.last_pdfs.clear();
        self.progress = (0, self.cards.len());
        let job = Job {
            cards: self.cards.clone(),
            name: self.job_name(),
            title: self.job_title(),
            settings: self.settings.clone(),
            options: self.options,
            save_pngs: self.save_pngs,
            out_root: self.out_root.clone(),
        };
        pipeline::generate(job, self.cache.clone(), self.notifier.clone());
    }

    fn handle_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::SetList(Ok(list)) => {
                    self.set_list = SetList::Ready(list);
                }
                Msg::SetList(Err(e)) => {
                    self.log(format!("Couldn't load the set list: {e}"), true);
                    self.set_list = SetList::Failed(e);
                }
                Msg::SetsLoaded(Ok(sets)) => {
                    self.loading_set = false;
                    let mut seen = HashSet::new();
                    let mut cards = Vec::new();
                    for set in &sets {
                        for c in &set.cards {
                            if seen.insert(c.key()) {
                                cards.push(c.clone());
                            }
                        }
                    }
                    let unknown = cards.iter().filter(|c| c.energy.is_some() && c.dex.is_none()).count();
                    self.log(
                        format!("Loaded {} – {} cards.", sets.iter().map(|s| s.code.as_str()).collect::<Vec<_>>().join(", "), cards.len()),
                        false,
                    );
                    if unknown > 0 {
                        self.log(format!("{unknown} Pokémon not matched to a Pokédex number (they sort last by Pokédex)."), false);
                    }
                    self.loaded = sets;
                    self.loaded_sources = self.requested_sources.take();
                    self.cards = cards;
                    self.art_fetching.clear();
                    self.art_failed.clear();
                    self.preview_index = 0;
                    self.preview_key = None;
                    self.preview_tex = None;
                    self.page_index = 0;
                    self.last_pdfs.clear();
                    self.resort();
                }
                Msg::SetsLoaded(Err(e)) => {
                    self.loading_set = false;
                    self.requested_sources = None;
                    self.log(e, true);
                }
                Msg::PreviewArt(key, res) => {
                    self.art_fetching.remove(&key);
                    if let Err(e) = res {
                        self.art_failed.insert(key);
                        self.log(format!("Couldn't load art for preview: {e}"), true);
                    }
                }
                Msg::Progress { done, total } => self.progress = (done, total),
                Msg::Log(m) => self.log(m, false),
                Msg::Finished(res) => {
                    self.generating = false;
                    match res {
                        Ok(paths) => {
                            for p in &paths {
                                self.log(format!("Saved {}", p.display()), false);
                            }
                            self.last_pdfs = paths;
                            self.done_dialog = true;
                        }
                        Err(e) => self.log(format!("Failed: {e}"), true),
                    }
                }
            }
        }
    }

    /// Returns cached art, starting a download if needed. `Err(())` means
    /// "not ready yet"; `Ok(None)` means "render without art".
    fn art_for(&mut self, card: &Card) -> Result<Option<std::sync::Arc<image::DynamicImage>>, ()> {
        if self.settings.style != Style::Art {
            return Ok(None);
        }
        let key = card.key();
        if let Some(a) = self.cache.lock().unwrap().get(&key).cloned() {
            return Ok(Some(a));
        }
        if self.art_failed.contains(&key) {
            return Ok(None);
        }
        if self.art_fetching.insert(key) {
            pipeline::load_preview_art(card, self.cache.clone(), self.notifier.clone());
        }
        Err(())
    }

    /// Re-renders the preview when the card or settings change.
    fn update_preview(&mut self, ctx: &egui::Context) {
        if self.cards.is_empty() {
            return;
        }
        let i = self.preview_index.min(self.cards.len() - 1);
        let card = self.cards[i].clone();
        let key = (card.key(), self.settings.clone(), self.frame());
        if self.preview_key.as_ref() == Some(&key) {
            return;
        }
        let Ok(art) = self.art_for(&card) else { return };
        let img = render::render(&card, art.as_deref(), &self.settings, self.frame(), PREVIEW_SCALE, true);
        let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
        self.preview_tex = Some(ctx.load_texture("preview", color, TextureOptions::LINEAR));
        self.preview_key = Some(key);
    }

    /// Renders small inserts for the cards on the page being previewed.
    fn update_page_thumbs(&mut self, ctx: &egui::Context) {
        if self.cards.is_empty() {
            return;
        }
        let key = (self.settings.clone(), self.frame());
        if self.thumbs_key.as_ref() != Some(&key) {
            self.thumbs.clear();
            self.thumbs_key = Some(key);
        }
        let pages = self.pages();
        let page = self.page_index.min(pages.len() - 1);
        for i in pages[page].iter().flatten().copied() {
            let card = self.cards[i].clone();
            if self.thumbs.contains_key(&card.key()) {
                continue;
            }
            let Ok(art) = self.art_for(&card) else { continue };
            let img = render::render(&card, art.as_deref(), &self.settings, self.frame(), THUMB_SCALE, true);
            let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
            let tex = ctx.load_texture(format!("thumb-{}", card.key()), color, TextureOptions::LINEAR);
            self.thumbs.insert(card.key(), tex);
        }
    }

    // ---------------------------------------------------------------- sources

    fn sources_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            let n = self.selected.len();
            let label = match (&self.set_list, n) {
                (SetList::Loading, _) => "Loading set list…".to_string(),
                (_, 0) => "Choose sets…".to_string(),
                (_, n) => format!("Choose sets… ({n} selected)"),
            };
            if ui.add_enabled(!self.busy(), egui::Button::new(RichText::new(label).strong())).clicked() {
                self.picker_open = !self.picker_open;
            }
            if let SetList::Failed(_) = self.set_list {
                if ui.button("Retry set list").clicked() {
                    self.set_list = SetList::Loading;
                    pipeline::load_set_list(self.notifier.clone());
                }
            }
            ui.separator();
            ui.label("or Limitless URL:");
            let resp = ui.add_enabled(
                !self.busy(),
                egui::TextEdit::singleline(&mut self.url_input)
                    .hint_text("https://limitlesstcg.com/cards/DLR")
                    .desired_width(300.0),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.add_enabled(!self.busy() && !self.url_input.trim().is_empty(), egui::Button::new("Add")).clicked() || enter)
                && !self.url_input.trim().is_empty()
            {
                let url = self.url_input.trim().to_string();
                self.add_url(url);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if self.loading_set { "Loading…" } else { "Load cards" };
                let has_sources = !self.selected.is_empty() || !self.urls.is_empty() || !self.url_input.trim().is_empty();
                let btn = egui::Button::new(RichText::new(label).strong());
                if ui.add_enabled(!self.busy() && has_sources, btn).clicked() {
                    self.start_load();
                }
            });
        });

        // Chips for what will be loaded.
        if !self.selected.is_empty() || !self.urls.is_empty() {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let mut remove_code = None;
                for code in &self.selected {
                    let text = format!("{} ({code})  ✕", self.set_name(code));
                    if ui.add_enabled(!self.busy(), egui::Button::new(RichText::new(text).small()).small()).on_hover_text("Remove").clicked() {
                        remove_code = Some(code.clone());
                    }
                }
                if let Some(c) = remove_code {
                    self.selected.remove(&c);
                }
                let mut remove_url = None;
                for (i, url) in self.urls.iter().enumerate() {
                    if ui.add_enabled(!self.busy(), egui::Button::new(RichText::new(format!("{url}  ✕")).small()).small()).clicked() {
                        remove_url = Some(i);
                    }
                }
                if let Some(i) = remove_url {
                    self.urls.remove(i);
                }
                if ui.add_enabled(!self.busy(), egui::Button::new(RichText::new("Clear all").small()).small()).clicked() {
                    self.selected.clear();
                    self.urls.clear();
                }
            });
        }
        if self.sources_changed() && !self.busy() {
            ui.add_space(6.0);
            egui::Frame::none()
                .fill(Color32::from_rgb(255, 243, 205))
                .rounding(6.0)
                .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Your set selection changed since the cards were loaded. Update or revert before exporting.")
                                .color(Color32::from_rgb(110, 80, 0)),
                        );
                        let can_update = !self.selected.is_empty() || !self.urls.is_empty();
                        if ui.add_enabled(can_update, egui::Button::new(RichText::new("Update cards").strong())).clicked() {
                            self.start_load();
                        }
                        if ui.button("Revert selection").clicked() {
                            self.revert_sources();
                        }
                    });
                });
        }
        ui.add_space(8.0);
    }

    fn set_picker(&mut self, ctx: &egui::Context) {
        if !self.picker_open {
            return;
        }
        let mut open = true;
        egui::Window::new("Choose sets")
            .open(&mut open)
            .default_size([460.0, 560.0])
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                let sets = match &self.set_list {
                    SetList::Ready(v) => v.clone(),
                    SetList::Loading => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Loading sets from Limitless TCG…");
                        });
                        return;
                    }
                    SetList::Failed(e) => {
                        ui.colored_label(Color32::from_rgb(220, 80, 80), format!("Couldn't load the set list: {e}"));
                        ui.label("You can still paste a Limitless URL in the main window.");
                        return;
                    }
                };
                ui.horizontal(|ui| {
                    ui.label("Filter:");
                    ui.add(egui::TextEdit::singleline(&mut self.picker_filter).hint_text("name or code").desired_width(200.0));
                    if ui.button("Clear selection").clicked() {
                        self.selected.clear();
                    }
                });
                ui.label(RichText::new(format!("{} selected", self.selected.len())).weak().small());
                ui.separator();
                let filter = self.picker_filter.trim().to_lowercase();
                let mut eras: Vec<String> = Vec::new();
                for s in &sets {
                    if !eras.contains(&s.era) {
                        eras.push(s.era.clone());
                    }
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (ei, era) in eras.iter().enumerate() {
                        let in_era: Vec<&SetInfo> = sets
                            .iter()
                            .filter(|s| &s.era == era)
                            .filter(|s| {
                                filter.is_empty() || s.name.to_lowercase().contains(&filter) || s.code.to_lowercase().contains(&filter)
                            })
                            .collect();
                        if in_era.is_empty() {
                            continue;
                        }
                        let picked = in_era.iter().filter(|s| self.selected.contains(&s.code)).count();
                        let header = if picked > 0 { format!("{era}  ({picked} selected)") } else { era.clone() };
                        egui::CollapsingHeader::new(RichText::new(header).strong())
                            .id_salt(("era", ei))
                            .default_open(ei == 0)
                            .open(if filter.is_empty() { None } else { Some(true) })
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if ui.small_button("Select all").clicked() {
                                        for s in &in_era {
                                            self.selected.insert(s.code.clone());
                                        }
                                    }
                                    if ui.small_button("Select none").clicked() {
                                        for s in &in_era {
                                            self.selected.remove(&s.code);
                                        }
                                    }
                                });
                                for s in &in_era {
                                    ui.horizontal(|ui| {
                                        let mut on = self.selected.contains(&s.code);
                                        if ui.checkbox(&mut on, format!("{}  ", s.name)).changed() {
                                            if on {
                                                self.selected.insert(s.code.clone());
                                            } else {
                                                self.selected.remove(&s.code);
                                            }
                                        }
                                        ui.label(RichText::new(&s.code).monospace().weak());
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            let date = s.date_label();
                                            let meta = if date.is_empty() { format!("{} cards", s.count) } else { format!("{date} · {} cards", s.count) };
                                            ui.label(RichText::new(meta).weak().small());
                                        });
                                    });
                                }
                            });
                    }
                });
            });
        if !open {
            self.picker_open = false;
        }
    }

    // --------------------------------------------------------------- settings

    fn settings_panel(&mut self, ui: &mut egui::Ui) {
        let hint = |ui: &mut egui::Ui, s: &str| {
            ui.label(RichText::new(s).weak().small());
        };

        ui.add_space(8.0);
        ui.heading("Order");
        ui.add_space(4.0);
        let before = self.sort;
        egui::ComboBox::from_label("Sort by")
            .selected_text(self.sort.by.label())
            .width(200.0)
            .show_ui(ui, |ui| {
                for by in SortBy::ALL {
                    ui.selectable_value(&mut self.sort.by, by, by.label());
                }
            });
        ui.checkbox(&mut self.sort.newest_first, "Newest sets first");
        if self.sort != before {
            self.resort();
        }
        ui.add_space(4.0);
        let can_stack = !self.options.duplex() && self.options.mode != Mode::PerCard;
        // (In a package, cut & stack applies to the imposed sheets.)
        ui.add_enabled_ui(can_stack, |ui| {
            ui.checkbox(&mut self.options.cut_stack, "Cut & stack order");
        });
        if can_stack {
            hint(
                ui,
                "Lays cards out so you can cut the whole stack of sheets at once, then put the \
                 piles on top of each other left-to-right, top-to-bottom — and they come out in order.",
            );
        } else if self.options.duplex() {
            hint(ui, "Not available with double-sided binder pages (each sheet is one binder page).");
        } else {
            hint(ui, "Not needed with one card per page.");
        }

        ui.add_space(12.0);
        ui.separator();
        ui.heading("Insert style");
        ui.add_space(4.0);
        ui.radio_value(&mut self.settings.style, Style::Art, "Full art");
        hint(ui, "Blurred card art with the number on top.");
        ui.radio_value(&mut self.settings.style, Style::PrinterFriendly, "Printer-friendly");
        hint(ui, "White insert with an outline, number and name. Uses very little ink.");
        ui.add_space(8.0);
        ui.add_enabled_ui(self.settings.style == Style::Art, |ui| {
            ui.label("Background blur");
            ui.add(egui::Slider::new(&mut self.settings.blur, 0.0..=60.0).step_by(1.0).show_value(true));
        });
        ui.checkbox(&mut self.settings.show_name, "Show card name");
        ui.checkbox(&mut self.settings.show_set, "Show set name");
        ui.add_enabled_ui(self.settings.show_set, |ui| {
            ui.indent("set_label", |ui| {
                let example = self.cards.get(self.preview_index).cloned();
                for (label, name) in [(SetLabel::Code, "Abbreviation"), (SetLabel::Name, "Full name"), (SetLabel::Both, "Both")] {
                    let text = match &example {
                        Some(c) => format!("{name}  ({})", label.text(c)),
                        None => match label {
                            SetLabel::Code => format!("{name}  (JTG)"),
                            SetLabel::Name => format!("{name}  (Journey Together)"),
                            SetLabel::Both => format!("{name}  (JTG - Journey Together)"),
                        },
                    };
                    ui.radio_value(&mut self.settings.set_label, label, text);
                }
            });
        });

        ui.add_space(12.0);
        ui.separator();
        ui.heading("Printing");
        ui.add_space(4.0);
        ui.radio_value(&mut self.options.mode, Mode::Home, "Home printer (Letter, 3 × 3)");
        ui.radio_value(&mut self.options.mode, Mode::Sheets, "Print shop: imposed sheets");
        ui.radio_value(&mut self.options.mode, Mode::PerCard, "Print shop: one card per page");
        ui.radio_value(&mut self.options.mode, Mode::Package, "Print shop: full package");
        ui.add_space(6.0);
        match self.options.mode {
            Mode::Home => {
                ui.radio_value(&mut self.options.double_sided, false, "Single-sided");
                ui.radio_value(&mut self.options.double_sided, true, "Double-sided (binder pages)");
                if self.options.double_sided {
                    hint(
                        ui,
                        "Each sheet makes one 9-pocket binder page: cards 1–9 on the front, 10–18 on \
                         the back. Print double-sided, flip on long edge, at 100% / actual size.",
                    );
                } else {
                    hint(ui, "Print at 100% / actual size.");
                }
                ui.add_space(8.0);
                ui.label("Spacing between inserts");
                ui.checkbox(&mut self.options.spacing.no_h_gap, "No horizontal gap (columns touch)");
                ui.checkbox(&mut self.options.spacing.no_v_gap, "No vertical gap (rows touch)");
                hint(ui, "Without a gap, neighbouring inserts share an edge, so one cut separates them.");
            }
            Mode::Sheets | Mode::Package => {
                if self.options.mode == Mode::Package {
                    hint(
                        ui,
                        "Exports three PDFs: imposed sheets with gutters, imposed sheets without \
                         gutters, and one card per page. Sheet size and marks below apply to all.",
                    );
                    ui.add_space(4.0);
                }
                let paper = &pdf::PAPERS[self.options.paper];
                egui::ComboBox::from_label("Sheet size").selected_text(paper.name).width(180.0).show_ui(ui, |ui| {
                    for (i, p) in pdf::PAPERS.iter().enumerate() {
                        ui.selectable_value(&mut self.options.paper, i, p.name);
                    }
                });
                let g = self.geometry();
                let orient = if g.page_w > g.page_h { "landscape" } else { "portrait" };
                hint(ui, &format!("{} × {} = {} cards per sheet ({orient}).", g.cols, g.rows, g.per_page()));
                ui.add_space(4.0);
                let gutter_label = if self.options.mode == Mode::Package {
                    "Preview without gutters"
                } else {
                    "No gutters (shared cuts)"
                };
                ui.checkbox(&mut self.options.no_gutter, gutter_label);
                hint(
                    ui,
                    "No gutters: neighbouring cards share a trim line, so each line between cards is \
                     one cut instead of two, and more cards may fit. Bleed stays on the outside edges. \
                     Cutting must be accurate, since any drift shows a sliver of the neighbouring card.",
                );
                if self.options.mode == Mode::Sheets {
                    let other = if self.options.no_gutter { "with gutters" } else { "without gutters" };
                    ui.checkbox(&mut self.options.both_gutters, format!("Also export a version {other}"));
                }
                ui.add_space(4.0);
                let m = &mut self.options.marks;
                ui.checkbox(&mut m.crop, "Crop marks");
                ui.checkbox(&mut m.registration, "Registration targets");
                ui.checkbox(&mut m.color_bars, "CMYK color bar");
                ui.checkbox(&mut m.slug, "Slug line (job info)");
                hint(
                    ui,
                    "Cards are square-cut with 1/8\" bleed. Images are tagged sRGB with an output \
                     intent; the printer's RIP converts to CMYK.",
                );
            }
            Mode::PerCard => {
                ui.checkbox(&mut self.options.marks.crop, "Crop marks");
                hint(
                    ui,
                    "Each page is one 2.5 × 3.5\" card plus 1/8\" bleed (2.75 × 3.75\"), with TrimBox \
                     and BleedBox set. This is what online card printers usually ask for.",
                );
            }
        }
        if !self.cards.is_empty() {
            let pages = self.pages().len();
            let n = self.cards.len();
            let line = match self.options.mode {
                Mode::Home if self.options.duplex() => format!("{n} cards → {pages} pages, {} sheets of paper", pages / 2),
                Mode::Home => format!("{n} cards → {pages} pages"),
                Mode::Sheets => format!("{n} cards → {pages} sheets"),
                Mode::Package => format!("{n} cards → {pages} sheets (previewed) + {n} single-card pages"),
                Mode::PerCard => format!("{n} cards → {pages} pages"),
            };
            ui.add_space(4.0);
            ui.label(line);
        }

        ui.add_space(12.0);
        ui.separator();
        ui.heading("Files");
        ui.add_space(4.0);
        ui.checkbox(&mut self.save_pngs, "Also save each insert as a PNG");
        ui.horizontal(|ui| {
            ui.label("Save to:");
            if ui.button("Change…").clicked() {
                if let Some(dir) = rfd::FileDialog::new().set_directory(&self.out_root).pick_folder() {
                    self.out_root = dir;
                }
            }
        });
        ui.label(RichText::new(self.out_root.display().to_string()).small().monospace());

        ui.add_space(16.0);
        let can_generate = !self.cards.is_empty() && !self.busy() && !self.sources_changed();
        let label = if self.options.variants().len() > 1 { "Generate PDFs" } else { "Generate PDF" };
        let button = egui::Button::new(RichText::new(label).size(16.0)).min_size(egui::vec2(ui.available_width(), 36.0));
        if ui.add_enabled(can_generate, button).clicked() {
            self.start_generate();
        }
        if self.sources_changed() {
            hint(ui, "Update or revert the set selection (top of the window) first.");
        }

        if self.generating {
            let (d, t) = self.progress;
            let frac = if t == 0 { 0.0 } else { d as f32 / t as f32 };
            ui.add(egui::ProgressBar::new(frac).text(format!("{d} / {t}")).animate(true));
        }
        if let Some(first) = self.last_pdfs.first().cloned() {
            ui.horizontal(|ui| {
                if self.last_pdfs.len() == 1 && ui.button("Open PDF").clicked() {
                    let _ = open::that(&first);
                }
                if ui.button(format!("Show in {}", file_manager())).clicked() {
                    reveal(&first);
                }
            });
        }
        ui.add_space(8.0);
    }

    // ---------------------------------------------------------------- preview

    fn preview_panel(&mut self, ui: &mut egui::Ui) {
        if self.cards.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new(
                        "Click “Choose sets…” to pick one or more sets, then “Load cards”.\n\n\
                         You can also add a Limitless TCG URL, e.g. https://limitlesstcg.com/cards/DLR",
                    )
                    .size(15.0)
                    .weak(),
                );
            });
            return;
        }
        let count = self.cards.len();
        let mut view = self.view;
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.heading(self.job_title());
            ui.label(RichText::new(format!("{count} cards")).weak());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.selectable_value(&mut view, View::Page, "Page");
                ui.selectable_value(&mut view, View::Insert, "Insert");
            });
        });
        if view != self.view {
            if view == View::Page {
                // Jump to the page holding the insert being previewed.
                let target = self.preview_index;
                self.page_index = self.pages().iter().position(|p| p.contains(&Some(target))).unwrap_or(0);
            }
            self.view = view;
        }
        match self.view {
            View::Insert => self.insert_preview(ui),
            View::Page => self.page_preview(ui),
        }
    }

    fn insert_preview(&mut self, ui: &mut egui::Ui) {
        let count = self.cards.len();
        let mut idx = self.preview_index.min(count - 1);
        ui.horizontal(|ui| {
            ui.label("Preview:");
            if ui.add_enabled(idx > 0, egui::Button::new("◀")).clicked() {
                idx -= 1;
            }
            egui::ComboBox::from_id_salt("preview_card")
                .width(300.0)
                .selected_text(self.cards[idx].label())
                .show_ui(ui, |ui| {
                    for (i, c) in self.cards.iter().enumerate() {
                        ui.selectable_value(&mut idx, i, c.label());
                    }
                });
            if ui.add_enabled(idx + 1 < count, egui::Button::new("▶")).clicked() {
                idx += 1;
            }
            if self.frame() == Frame::Bleed {
                ui.label(RichText::new("Dashed line = trim. Everything outside it is bleed.").weak().small());
            }
        });
        self.preview_index = idx;
        ui.add_space(8.0);

        let (fw, fh) = self.frame().size();
        let ratio = fw as f32 / fh as f32;
        let avail = ui.available_size();
        let h = (avail.y - 8.0).min(avail.x / ratio).max(100.0);
        let size = egui::vec2(h * ratio, h);
        let key = self.cards[idx].key();
        let frame = self.frame();
        ui.vertical_centered(|ui| match &self.preview_tex {
            Some(tex) if self.preview_key.as_ref().is_some_and(|(k, _, f)| *k == key && *f == frame) => {
                let resp = ui.add(egui::Image::new(tex).fit_to_exact_size(size));
                if frame == Frame::Bleed {
                    let r = resp.rect;
                    let k = r.width() / fw as f32;
                    let b = render::BLEED_PX as f32 * k;
                    let trim = egui::Rect::from_min_max(r.min + egui::vec2(b, b), r.max - egui::vec2(b, b));
                    dashed_rect(ui.painter(), trim, Color32::from_rgb(230, 60, 60));
                }
            }
            _ => {
                ui.add_sized(size, egui::Spinner::new());
            }
        });
    }

    /// Shows a whole printed page exactly as it will be laid out in the PDF.
    fn page_preview(&mut self, ui: &mut egui::Ui) {
        let pages = self.pages();
        let geo = self.geometry();
        let total = pages.len();
        let mut p = self.page_index.min(total - 1);
        ui.horizontal(|ui| {
            if ui.add_enabled(p > 0, egui::Button::new("◀")).clicked() {
                p -= 1;
            }
            let noun = if self.options.mode == Mode::Sheets { "Sheet" } else { "Page" };
            let mut label = format!("{noun} {} of {total}", p + 1);
            if self.options.duplex() {
                let side = if p % 2 == 0 { "front" } else { "back" };
                label += &format!("  ·  sheet {}, {side}", p / 2 + 1);
            }
            ui.label(label);
            if ui.add_enabled(p + 1 < total, egui::Button::new("▶")).clicked() {
                p += 1;
            }
            ui.label(RichText::new("Click an insert to view it larger.").weak().small());
        });
        self.page_index = p;
        ui.add_space(8.0);

        let ratio = geo.page_w / geo.page_h;
        let avail = ui.available_size();
        let h = (avail.y - 12.0).min((avail.x - 12.0) / ratio).max(100.0);
        let size = egui::vec2(h * ratio, h);
        let mut clicked = None;
        let rounded = self.options.rounded();
        let slug_text = format!("{} · {} {} of {}", self.job_title(), "sheet", p + 1, total);
        ui.vertical_centered(|ui| {
            let (page, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(page.translate(egui::vec2(3.0, 3.0)), 2.0, Color32::from_black_alpha(70));
            painter.rect_filled(page, 0.0, Color32::WHITE);
            let k = page.width() / geo.page_w;
            let to_screen = |x: f32, y: f32| page.min + egui::vec2(x * k, y * k);
            let rounding = if rounded { pdf::CORNER_RADIUS * k } else { 0.0 };
            for (cell, c) in geo.cells.iter().enumerate() {
                let [x, y, w, h] = c.clip;
                let r = egui::Rect::from_min_size(to_screen(x, y), egui::vec2(w * k, h * k));
                // Part of the full (bleed) image that shows through the clip.
                let [ix, iy, iw, ih] = c.image;
                let uv = egui::Rect::from_min_max(
                    egui::pos2((x - ix) / iw, (y - iy) / ih),
                    egui::pos2((x + w - ix) / iw, (y + h - iy) / ih),
                );
                let Some(i) = pages[p][cell] else {
                    painter.rect_stroke(r, rounding, egui::Stroke::new(1.0_f32, Color32::from_gray(225)));
                    continue;
                };
                let card = &self.cards[i];
                match self.thumbs.get(&card.key()) {
                    Some(tex) => {
                        painter.image(tex.id(), r, uv, Color32::WHITE);
                    }
                    None => {
                        painter.rect_filled(r, rounding, Color32::from_gray(235));
                        painter.text(
                            r.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("#{}", card.display_number()),
                            egui::FontId::proportional(14.0),
                            Color32::from_gray(150),
                        );
                    }
                }
                if !rounded {
                    let [tx, ty, tw, th] = c.trim;
                    let t = egui::Rect::from_min_size(to_screen(tx, ty), egui::vec2(tw * k, th * k));
                    dashed_rect(painter, t, Color32::from_white_alpha(140));
                }
                let resp = ui
                    .interact(r, ui.id().with(("page_cell", cell)), egui::Sense::click())
                    .on_hover_text(card.label())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.clicked() {
                    clicked = Some(i);
                }
            }
            let ink = egui::Stroke::new(1.0_f32, Color32::BLACK);
            for m in &geo.marks {
                match *m {
                    Mark::Line { from, to } => {
                        painter.line_segment([to_screen(from.0, from.1), to_screen(to.0, to.1)], ink);
                    }
                    Mark::Target { cx, cy, r } => {
                        let c = to_screen(cx, cy);
                        painter.circle_stroke(c, r * k, ink);
                        painter.line_segment([c - egui::vec2(r * k * 1.5, 0.0), c + egui::vec2(r * k * 1.5, 0.0)], ink);
                        painter.line_segment([c - egui::vec2(0.0, r * k * 1.5), c + egui::vec2(0.0, r * k * 1.5)], ink);
                    }
                    Mark::Patch { rect: [x, y, w, h], cmyk: [c, m, yy, kk] } => {
                        let ch = |v: f32| ((1.0 - v) * (1.0 - kk) * 255.0).round() as u8;
                        let r = egui::Rect::from_min_size(to_screen(x, y), egui::vec2(w * k, h * k));
                        painter.rect_filled(r, 0.0, Color32::from_rgb(ch(c), ch(m), ch(yy)));
                    }
                }
            }
            if let Some((sx, sy)) = geo.slug {
                painter.text(
                    to_screen(sx, sy),
                    egui::Align2::LEFT_TOP,
                    &slug_text,
                    egui::FontId::proportional((pdf::SLUG_H * 0.8 * k).max(6.0)),
                    Color32::from_gray(60),
                );
            }
        });
        if let Some(i) = clicked {
            self.preview_index = i;
            self.view = View::Insert;
        }
    }
}

/// "Finder", "File Explorer" or "file manager", for button labels.
fn file_manager() -> &'static str {
    if cfg!(target_os = "macos") {
        "Finder"
    } else if cfg!(target_os = "windows") {
        "File Explorer"
    } else {
        "file manager"
    }
}

/// Opens the file manager with `path` selected (or its folder, as a fallback).
fn reveal(path: &std::path::Path) {
    let ok = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg("-R").arg(path).spawn().is_ok()
    } else if cfg!(target_os = "windows") {
        let mut arg = std::ffi::OsString::from("/select,");
        arg.push(path);
        std::process::Command::new("explorer").arg(arg).spawn().is_ok()
    } else {
        false
    };
    if !ok {
        if let Some(dir) = path.parent() {
            let _ = open::that(dir);
        }
    }
}

impl App {
    fn done_dialog(&mut self, ctx: &egui::Context) {
        if !self.done_dialog || self.last_pdfs.is_empty() {
            return;
        }
        // Dim the app behind the dialog.
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("done_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(110));
                ui.allocate_rect(screen, egui::Sense::click());
            });
        let mut close = false;
        let n = self.last_pdfs.len();
        egui::Window::new(if n == 1 { "Your PDF is ready" } else { "Your PDFs are ready" })
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_min_width(380.0);
                if let Some(dir) = self.last_pdfs[0].parent() {
                    ui.label(RichText::new(format!("Saved in {}", dir.display())).weak().small());
                }
                ui.add_space(6.0);
                for p in self.last_pdfs.clone() {
                    ui.horizontal(|ui| {
                        let name = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                        ui.label(RichText::new(name).monospace());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Open").clicked() {
                                let _ = open::that(&p);
                            }
                        });
                    });
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let show = egui::Button::new(RichText::new(format!("Show in {}", file_manager())).strong());
                    if ui.add(show).clicked() {
                        reveal(&self.last_pdfs[0]);
                        close = true;
                    }
                    if n == 1 && ui.button("Open PDF").clicked() {
                        let _ = open::that(&self.last_pdfs[0]);
                        close = true;
                    }
                    if ui.button("Close").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        close = true;
                    }
                });
            });
        if close {
            self.done_dialog = false;
        }
    }
}

fn dashed_rect(painter: &egui::Painter, r: egui::Rect, color: Color32) {
    let stroke = egui::Stroke::new(1.0_f32, color);
    let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    for pair in corners.windows(2) {
        painter.extend(egui::Shape::dashed_line(&[pair[0], pair[1]], stroke, 6.0, 4.0));
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_messages();
        match self.view {
            View::Insert => self.update_preview(ctx),
            View::Page => self.update_page_thumbs(ctx),
        }

        egui::TopBottomPanel::top("sources").show(ctx, |ui| self.sources_bar(ui));

        egui::TopBottomPanel::bottom("log").resizable(true).default_height(110.0).show(ctx, |ui| {
            egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                for (line, is_err) in &self.log {
                    let text = RichText::new(line).small().monospace();
                    ui.label(if *is_err { text.color(Color32::from_rgb(220, 80, 80)) } else { text });
                }
            });
        });

        egui::SidePanel::left("settings").resizable(false).exact_width(320.0).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_enabled_ui(!self.generating, |ui| self.settings_panel(ui));
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| self.preview_panel(ui));
        self.set_picker(ctx);
        self.done_dialog(ctx);
    }
}
