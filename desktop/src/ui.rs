//! Dioxus UI for Pokémon Inserts (v0.5.0).
//!
//! Uses the Material-inspired framed-sheet design system from `desktop/ui/`
//! with card-back blue/red/yellow/white tokens, embedded IBM Plex fonts, and
//! full feature parity with v0.4.0 across desktop and future web targets.

use crate::pdf::{self, Mark, Mode};
use crate::platform;
use crate::render::{self, Frame, RenderSettings, SetLabel, Style};
use crate::scrape::{self, Card, CardSet, SetInfo};
use crate::sort::{self, SortBy, SortOptions};
use dioxus::prelude::*;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

#[cfg(feature = "desktop")]
use crate::pipeline::{self, ImageCache, Job, Msg, Notifier};

const PREVIEW_SCALE: f32 = 0.8;
const THUMB_SCALE: f32 = 0.3;

const APP_CSS: &str = include_str!("../ui/app.css");
const STYLES_CSS: &str = include_str!("../ui/styles.css");
const MARK_SVG: &str = include_str!("../assets/brand/mark.svg");
const FONT_SANS: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans[wdth,wght].ttf");
const FONT_MONO_REG: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf");
const FONT_MONO_MED: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-Medium.ttf");

/// Builds the complete stylesheet once, replacing external font URLs with embedded base64 data URIs.
fn embedded_css() -> &'static str {
    static CSS: OnceLock<String> = OnceLock::new();
    CSS.get_or_init(|| {
        let sans_b64 = platform::base64_encode(FONT_SANS);
        let mono_reg_b64 = platform::base64_encode(FONT_MONO_REG);
        let mono_med_b64 = platform::base64_encode(FONT_MONO_MED);

        let stripped_styles: String = STYLES_CSS
            .lines()
            .filter(|line| !line.trim_start().starts_with("@font-face"))
            .collect::<Vec<_>>()
            .join("\n");

        let extras = r#"
/* v0.5.0 additions for full v0.4.0 parity and real rendered previews */
.insert-img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; display: block; }
.insert .trim.bleed-exact { inset: 3.375% 4.6%; }
.page .mini { overflow: hidden; }
.page .mini .mini-img { position: absolute; max-width: none; display: block; pointer-events: none; }
.page .mini .mini-trim { position: absolute; border: 1px dashed rgba(255,255,255,0.65); pointer-events: none; box-sizing: border-box; }
.page .page-marks { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; overflow: visible; }
.seg.wrap { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); width: 100%; }
.seg.wrap button:first-child::before { border-radius: var(--radius-control) 0 0 0; }
.seg.wrap button:nth-child(2)::before { border-radius: 0 var(--radius-control) 0 0; }
.seg.wrap button:nth-child(3)::before { border-radius: 0 0 0 var(--radius-control); top: 5px; }
.seg.wrap button:nth-child(4)::before { border-radius: 0 0 var(--radius-control) 0; top: 5px; }
.seg.three { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); width: 100%; }
.seg button:disabled { color: var(--muted); cursor: not-allowed; }
.seg button:disabled::before { background: var(--raised); }
.counts.scroll { display: flex; overflow-x: auto; padding-bottom: 4px; }
.counts.scroll .count-card { flex: none; min-width: 112px; }
.url-row { display: grid; grid-template-columns: 52px minmax(0, 1fr) var(--hit); align-items: center; gap: 12px; min-height: var(--row-height); padding: 2px 0; border-top: 1px solid var(--rule); }
.url-row .name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: var(--font-mono); font-size: var(--fs-small); }
.card-step { display: flex; align-items: center; gap: 4px; margin-top: 12px; margin-bottom: 12px; }
.card-step .selector { flex: 1; margin: 0; min-width: 0; }
.pmap-grid.dyn { width: 100%; max-width: 184px; }
.pmap.lg .pmap-grid.dyn { max-width: none; }
.pmap-cell.compact { height: 34px; font-size: 11px; }
.radio-stack { display: grid; gap: 2px; margin-top: 8px; }
.radio-row { display: flex; align-items: flex-start; gap: 10px; padding: 6px 0; cursor: pointer; }
.radio-row input { margin-top: 3px; accent-color: var(--accent); cursor: pointer; }
.radio-row.disabled { color: var(--muted); cursor: not-allowed; }
.pane-section .well + .well { margin-top: 12px; }
.field + .switch-row, .seg + .helper, .field + .field { margin-top: 8px; }
.btn.sm { height: 32px; min-width: 32px; padding: 0 10px; font-size: var(--fs-small); }
.btn.sm::before { inset: 0; }
.act-badge { position: absolute; top: 8px; right: 8px; width: 7px; height: 7px; border-radius: 50%; background: var(--negative); }
.nav-item { margin: 0 8px; padding: 4px 12px; }
.nav-item[aria-current="page"] { background: var(--active); }
.tabs button[aria-selected="true"] { border-bottom: 2px solid var(--accent); margin-bottom: -1px; }
@media (max-width: 1100px) { .nav-item { margin: 0 6px; padding: 6px 4px; } }
@media (max-width: 640px) { .nav-item { margin: 0 8px; padding: 6px 12px; } }
"#;

        format!(
            "@font-face {{ font-family: \"IBM Plex Sans\"; src: url(\"data:font/ttf;base64,{sans_b64}\") format(\"truetype\"); font-weight: 100 700; font-stretch: 85% 100%; font-display: swap; }}\n\
             @font-face {{ font-family: \"IBM Plex Mono\"; src: url(\"data:font/ttf;base64,{mono_reg_b64}\") format(\"truetype\"); font-weight: 400; font-display: swap; }}\n\
             @font-face {{ font-family: \"IBM Plex Mono\"; src: url(\"data:font/ttf;base64,{mono_med_b64}\") format(\"truetype\"); font-weight: 500; font-display: swap; }}\n\
             {APP_CSS}\n{stripped_styles}\n{extras}"
        )
    })
}

fn mark_data_uri() -> &'static str {
    static URI: OnceLock<String> = OnceLock::new();
    URI.get_or_init(|| format!("data:image/svg+xml;base64,{}", platform::base64_encode(MARK_SVG.as_bytes())))
}

#[derive(Clone, Default)]
pub struct InitialArgs {
    pub initial_url: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Route {
    Sets,
    Order,
    Style,
    Printing,
    Files,
}

impl Route {
    const ALL: [Route; 5] = [Route::Sets, Route::Order, Route::Style, Route::Printing, Route::Files];

    fn label(self) -> &'static str {
        match self {
            Route::Sets => "Sets",
            Route::Order => "Order",
            Route::Style => "Insert style",
            Route::Printing => "Printing",
            Route::Files => "Files",
        }
    }

    fn index(self) -> usize {
        match self {
            Route::Sets => 0,
            Route::Order => 1,
            Route::Style => 2,
            Route::Printing => 3,
            Route::Files => 4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PageTab {
    Sheet,
    All,
}

#[derive(Clone, PartialEq)]
enum SetListState {
    Loading,
    Ready(Vec<SetInfo>),
    Failed(String),
}

#[derive(Clone)]
struct LogEntry {
    time: String,
    msg: String,
    err: bool,
}

#[derive(Clone)]
struct LastExport {
    files: Vec<PathBuf>,
    pages: usize,
    sheet: String,
    date: String,
}

#[derive(Clone)]
struct Snack {
    msg: String,
    err: bool,
    undo_code: Option<String>,
    retry_load: bool,
}

#[derive(Clone)]
enum ActiveDialog {
    Export,
    Enlarge(usize),
}

struct AppState {
    route: Route,
    set_list: SetListState,
    selected: BTreeSet<String>,
    urls: Vec<String>,
    url_input: String,
    url_error: Option<String>,

    loaded: Vec<CardSet>,
    loaded_sources: Option<(BTreeSet<String>, Vec<String>)>,
    requested_sources: Option<(BTreeSet<String>, Vec<String>)>,
    cards: Vec<Card>,
    loading_set: bool,
    sort: SortOptions,

    settings: RenderSettings,
    options: pdf::Options,
    save_pngs: bool,
    out_root: PathBuf,

    page_index: usize,
    page_tab: PageTab,
    preview_index: usize,
    list_open: bool,

    picker_open: bool,
    picker_filter: String,
    picker_era: String,
    menu_open: bool,
    activity_open: bool,
    dialog: Option<ActiveDialog>,
    snack: Option<Snack>,

    generating: bool,
    progress: (usize, usize),
    log: Vec<LogEntry>,
    last_export: Option<LastExport>,

    preview_uri: Option<String>,
    preview_key: Option<(String, RenderSettings, Frame)>,
    thumbs: HashMap<String, String>,
    thumbs_key: Option<(RenderSettings, Frame)>,
    art_fetching: HashSet<String>,
    art_failed: HashSet<String>,
    #[cfg(feature = "desktop")]
    cache: ImageCache,
    #[cfg(feature = "desktop")]
    notifier: Notifier,
    #[cfg(feature = "desktop")]
    rx: Option<tokio::sync::mpsc::UnboundedReceiver<Msg>>,
}

impl AppState {
    fn new(
        #[cfg(feature = "desktop")] cache: ImageCache,
        #[cfg(feature = "desktop")] notifier: Notifier,
        #[cfg(feature = "desktop")] rx: tokio::sync::mpsc::UnboundedReceiver<Msg>,
    ) -> Self {
        Self {
            route: Route::Sets,
            set_list: SetListState::Loading,
            selected: BTreeSet::new(),
            urls: Vec::new(),
            url_input: String::new(),
            url_error: None,
            loaded: Vec::new(),
            loaded_sources: None,
            requested_sources: None,
            cards: Vec::new(),
            loading_set: false,
            sort: SortOptions::default(),
            settings: RenderSettings::default(),
            options: pdf::Options::default(),
            save_pngs: false,
            out_root: platform::default_out_root(),
            page_index: 0,
            page_tab: PageTab::Sheet,
            preview_index: 0,
            list_open: false,
            picker_open: false,
            picker_filter: String::new(),
            picker_era: "all".to_string(),
            menu_open: false,
            activity_open: false,
            dialog: None,
            snack: None,
            generating: false,
            progress: (0, 0),
            log: Vec::new(),
            last_export: None,
            preview_uri: None,
            preview_key: None,
            thumbs: HashMap::new(),
            thumbs_key: None,
            art_fetching: HashSet::new(),
            art_failed: HashSet::new(),
            #[cfg(feature = "desktop")]
            cache,
            #[cfg(feature = "desktop")]
            notifier,
            #[cfg(feature = "desktop")]
            rx: Some(rx),
        }
    }

    fn busy(&self) -> bool {
        self.loading_set || self.generating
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
            SetListState::Ready(v) => v,
            _ => &[],
        }
    }

    fn sources_changed(&self) -> bool {
        let current = (self.selected.clone(), self.urls.clone());
        match &self.loaded_sources {
            Some(loaded) => *loaded != current,
            None => !self.selected.is_empty() || !self.urls.is_empty(),
        }
    }

    fn log_msg(&mut self, msg: impl Into<String>, err: bool) {
        self.log.push(LogEntry { time: now_hhmm(), msg: msg.into(), err });
    }

    fn toast(&mut self, msg: impl Into<String>, err: bool) {
        self.snack = Some(Snack { msg: msg.into(), err, undo_code: None, retry_load: false });
    }

    fn geometry(&self) -> pdf::Geometry {
        pdf::geometry(&self.options)
    }

    fn pages(&self) -> Vec<Vec<Option<usize>>> {
        let per_page = self.geometry().per_page();
        pdf::layout(self.cards.len(), per_page, self.options.duplex(), self.options.stacked())
    }

    fn selected_set_infos(&self) -> Vec<SetInfo> {
        let mut list: Vec<SetInfo> = self
            .set_infos()
            .iter()
            .filter(|s| self.selected.contains(&s.code))
            .cloned()
            .collect();
        list.sort_by(|a, b| {
            if self.sort.newest_first {
                b.release.cmp(&a.release).then_with(|| a.code.cmp(&b.code))
            } else {
                a.release.cmp(&b.release).then_with(|| a.code.cmp(&b.code))
            }
        });
        list
    }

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

    fn resort(&mut self) {
        let current = self.cards.get(self.preview_index).map(Card::key);
        sort::sort_cards(&mut self.cards, self.sort);
        self.preview_index = current
            .and_then(|k| self.cards.iter().position(|c| c.key() == k))
            .unwrap_or(0);
    }

    fn clear_loaded_cards(&mut self) {
        self.loaded.clear();
        self.loaded_sources = None;
        self.requested_sources = None;
        self.cards.clear();
        self.preview_index = 0;
        self.preview_key = None;
        self.preview_uri = None;
        self.thumbs.clear();
        self.thumbs_key = None;
        self.page_index = 0;
    }

    fn sync_sources(&mut self) {
        if self.busy() {
            return;
        }
        if self.selected.is_empty() && self.urls.is_empty() {
            self.clear_loaded_cards();
            return;
        }
        if !self.sources_changed() && !self.cards.is_empty() {
            return;
        }
        self.start_load();
    }

    fn start_load(&mut self) {
        if self.busy() {
            return;
        }
        let mut urls: Vec<String> = self
            .set_infos()
            .iter()
            .filter(|s| self.selected.contains(&s.code))
            .map(|s| s.url())
            .collect();
        urls.extend(self.urls.iter().cloned());
        if urls.is_empty() {
            self.clear_loaded_cards();
            return;
        }
        #[cfg(feature = "desktop")]
        {
            let info: HashMap<String, (u32, String)> = self
                .set_infos()
                .iter()
                .map(|s| (s.code.clone(), (s.release, s.name.clone())))
                .collect();
            self.requested_sources = Some((self.selected.clone(), self.urls.clone()));
            self.loading_set = true;
            self.log_msg(
                format!("Fetching {} source{}…", urls.len(), if urls.len() == 1 { "" } else { "s" }),
                false,
            );
            pipeline::load_sets(urls, info, self.notifier.clone());
        }
        #[cfg(not(feature = "desktop"))]
        {
            self.toast("Web fetching requires the Vercel Limitless proxy (see TODO.md).", true);
        }
    }

    fn add_url_from_input(&mut self) {
        if self.busy() {
            return;
        }
        match scrape::normalize_url(&self.url_input) {
            Ok((normalized, _code)) => {
                self.url_error = None;
                if self.urls.contains(&normalized) {
                    self.url_error = Some("That Limitless URL is already added.".to_string());
                    return;
                }
                self.urls.push(normalized);
                self.url_input.clear();
                self.start_load();
            }
            Err(e) => {
                self.url_error = Some(e.to_string());
            }
        }
    }

    fn start_generate(&mut self) {
        if self.cards.is_empty() || self.busy() || self.sources_changed() {
            return;
        }
        #[cfg(feature = "desktop")]
        {
            self.generating = true;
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
        #[cfg(not(feature = "desktop"))]
        {
            self.toast("PDF export on web will trigger a browser download once WASM worker is wired.", true);
        }
    }

    #[cfg(feature = "desktop")]
    fn art_for(&mut self, card: &Card) -> Result<Option<Arc<image::DynamicImage>>, ()> {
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

    #[cfg(not(feature = "desktop"))]
    fn art_for(&mut self, _card: &Card) -> Result<Option<Arc<()>>, ()> {
        Ok(None)
    }

    fn refresh_previews(&mut self) {
        if self.cards.is_empty() {
            self.preview_uri = None;
            self.preview_key = None;
            self.thumbs.clear();
            self.thumbs_key = None;
            return;
        }

        let idx = self.preview_index.min(self.cards.len() - 1);
        self.preview_index = idx;
        let card = self.cards[idx].clone();
        let frame = self.frame();
        let pkey = (card.key(), self.settings.clone(), frame);
        if self.preview_key.as_ref() != Some(&pkey) {
            if let Ok(art) = self.art_for(&card) {
                #[cfg(feature = "desktop")]
                let img = render::render(&card, art.as_deref(), &self.settings, frame, PREVIEW_SCALE, true);
                #[cfg(not(feature = "desktop"))]
                let img = {
                    let _ = art;
                    render::render(&card, None, &self.settings, frame, PREVIEW_SCALE, true)
                };
                self.preview_uri = Some(platform::rgba_to_png_data_uri(&img));
                self.preview_key = Some(pkey);
            } else {
                self.preview_uri = None;
            }
        }

        let tkey = (self.settings.clone(), frame);
        if self.thumbs_key.as_ref() != Some(&tkey) {
            self.thumbs.clear();
            self.thumbs_key = Some(tkey);
        }
        let pages = self.pages();
        if pages.is_empty() {
            return;
        }
        let page = self.page_index.min(pages.len() - 1);
        self.page_index = page;
        for i in pages[page].iter().flatten().copied() {
            let card = self.cards[i].clone();
            if self.thumbs.contains_key(&card.key()) {
                continue;
            }
            if let Ok(art) = self.art_for(&card) {
                #[cfg(feature = "desktop")]
                let img = render::render(&card, art.as_deref(), &self.settings, frame, THUMB_SCALE, true);
                #[cfg(not(feature = "desktop"))]
                let img = {
                    let _ = art;
                    render::render(&card, None, &self.settings, frame, THUMB_SCALE, true)
                };
                self.thumbs.insert(card.key(), platform::rgba_to_png_data_uri(&img));
            }
        }
    }

    #[cfg(feature = "desktop")]
    fn handle_msg(&mut self, msg: Msg) {
        match msg {
            Msg::SetList(Ok(list)) => {
                let count = list.len();
                self.set_list = SetListState::Ready(list);
                self.log_msg(format!("Set list loaded · {count} sets"), false);
            }
            Msg::SetList(Err(e)) => {
                self.log_msg(format!("Couldn't load the set list: {e}"), true);
                self.set_list = SetListState::Failed(e);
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
                self.log_msg(
                    format!(
                        "Loaded {} – {} cards",
                        sets.iter().map(|s| s.code.as_str()).collect::<Vec<_>>().join(", "),
                        cards.len()
                    ),
                    false,
                );
                if unknown > 0 {
                    self.log_msg(
                        format!("{unknown} Pokémon not matched to a Pokédex number (they sort last by Pokédex)."),
                        false,
                    );
                }
                self.loaded = sets;
                self.loaded_sources = self.requested_sources.take();
                self.cards = cards;
                self.art_fetching.clear();
                self.art_failed.clear();
                self.preview_index = 0;
                self.preview_key = None;
                self.preview_uri = None;
                self.thumbs.clear();
                self.thumbs_key = None;
                self.page_index = 0;
                self.resort();
                self.refresh_previews();
            }
            Msg::SetsLoaded(Err(e)) => {
                self.loading_set = false;
                self.requested_sources = None;
                self.log_msg(e.clone(), true);
                self.snack = Some(Snack {
                    msg: format!("Couldn't load cards: {e}"),
                    err: true,
                    undo_code: None,
                    retry_load: true,
                });
            }
            Msg::PreviewArt(key, res) => {
                self.art_fetching.remove(&key);
                if let Err(e) = res {
                    self.art_failed.insert(key);
                    self.log_msg(format!("Couldn't load art for preview: {e}"), true);
                }
                self.refresh_previews();
            }
            Msg::Progress { done, total } => {
                self.progress = (done, total);
            }
            Msg::Log(m) => {
                self.log_msg(m, false);
            }
            Msg::Finished(res) => {
                self.generating = false;
                match res {
                    Ok(paths) => {
                        for p in &paths {
                            self.log_msg(format!("Saved {}", p.display()), false);
                        }
                        let pages = self.pages().len();
                        let sheet = match self.options.mode {
                            Mode::Home => "Letter".to_string(),
                            Mode::PerCard => "2.75 x 3.75 in".to_string(),
                            Mode::Sheets | Mode::Package => pdf::PAPERS[self.options.paper]
                                .name
                                .split(" (")
                                .next()
                                .unwrap_or("Sheet")
                                .to_string(),
                        };
                        self.last_export = Some(LastExport {
                            files: paths,
                            pages,
                            sheet,
                            date: now_hhmm(),
                        });
                        self.dialog = Some(ActiveDialog::Export);
                    }
                    Err(e) => {
                        self.log_msg(format!("Failed: {e}"), true);
                        self.toast(format!("Export failed: {e}"), true);
                    }
                }
            }
        }
    }

    fn nav_summary(&self, route: Route) -> String {
        match route {
            Route::Sets => {
                if self.loading_set {
                    "Loading cards…".into()
                } else if self.selected.is_empty() && self.urls.is_empty() {
                    "No sets".into()
                } else {
                    let mut parts: Vec<String> = self.selected.iter().cloned().collect();
                    if !self.urls.is_empty() {
                        parts.push(format!("{} URL{}", self.urls.len(), if self.urls.len() == 1 { "" } else { "s" }));
                    }
                    parts.join(", ")
                }
            }
            Route::Order => {
                if self.options.stacked() {
                    "Cut & stack".into()
                } else if self.sort.newest_first {
                    format!("{} · newest first", short_sort_label(self.sort.by))
                } else {
                    short_sort_label(self.sort.by).into()
                }
            }
            Route::Style => match self.settings.style {
                Style::Art => format!("Blur {} px · {}", self.settings.blur.round() as i32, style_parts(&self.settings)),
                Style::PrinterFriendly => format!("Printer-friendly · {}", style_parts(&self.settings)),
            },
            Route::Printing => match self.options.mode {
                Mode::Home if self.options.duplex() => "Home · Double-sided".into(),
                Mode::Home => "Home · Letter".into(),
                Mode::Sheets => {
                    let name = pdf::PAPERS[self.options.paper].name.split(" (").next().unwrap_or("Sheet");
                    if self.options.no_gutter { format!("Sheets · {name} · no gutter") } else { format!("Sheets · {name}") }
                }
                Mode::PerCard => "Print shop · Per card".into(),
                Mode::Package => "Print shop · Full package".into(),
            },
            Route::Files => {
                if self.save_pngs { "PDF + PNGs".into() } else { "PDF only".into() }
            }
        }
    }

    fn title_finding(&self) -> String {
        let pages = self.pages();
        let n = self.cards.len();
        let sn = pages.len();
        match self.route {
            Route::Sets => {
                if self.loading_set {
                    return "Fetching cards from Limitless TCG…".into();
                }
                if n == 0 {
                    return "No sets loaded yet".into();
                }
                let empty_pockets: usize = pages.iter().map(|pk| pk.iter().filter(|x| x.is_none()).count()).sum();
                if empty_pockets == 0 {
                    format!("{n} cards fill {sn} sheets; every pocket is filled.")
                } else {
                    format!("{n} cards across {sn} pages ({empty_pockets} empty pockets).")
                }
            }
            Route::Order => {
                if self.options.stacked() {
                    format!("Cut & stack: each pile holds {sn} inserts in order.")
                } else {
                    format!(
                        "{}, {} set first.",
                        self.sort.by.label(),
                        if self.sort.newest_first { "newest" } else { "oldest" }
                    )
                }
            }
            Route::Style => match self.settings.style {
                Style::Art => format!("Full art, {}, background blur {} px.", style_parts(&self.settings), self.settings.blur.round() as i32),
                Style::PrinterFriendly => format!("Printer-friendly outline, {}.", style_parts(&self.settings)),
            },
            Route::Printing => printing_summary_line(&self.options, &self.geometry(), n, sn),
            Route::Files => {
                if self.save_pngs {
                    format!("PDF and {n} PNGs, saved to the folder below.")
                } else {
                    "PDF only, saved to the folder below.".into()
                }
            }
        }
    }
}

fn short_sort_label(by: SortBy) -> &'static str {
    match by {
        SortBy::SetNumber => "Set, then number",
        SortBy::Pokedex => "Pokédex number",
        SortBy::Name => "Card name",
        SortBy::Type => "Energy type",
        SortBy::Rarity => "Rarity",
    }
}

fn style_parts(s: &RenderSettings) -> &'static str {
    match (s.show_name, s.show_set) {
        (true, true) => "name + set",
        (true, false) => "name",
        (false, true) => "set",
        (false, false) => "number only",
    }
}

fn printing_summary_line(options: &pdf::Options, geo: &pdf::Geometry, cards: usize, pages: usize) -> String {
    let orient = if geo.page_w > geo.page_h { "landscape" } else { "portrait" };
    match options.mode {
        Mode::Home if options.duplex() => {
            if cards == 0 {
                "Home print · Letter · 3×3 double-sided".into()
            } else {
                format!("{cards} cards → {pages} pages ({} sheets of Letter paper, double-sided)", pages / 2)
            }
        }
        Mode::Home => {
            if cards == 0 {
                "Home print · Letter 8.5 × 11 in · 3×3".into()
            } else {
                format!("Home print · Letter 8.5 × 11 in · 3×3 · {pages} pages")
            }
        }
        Mode::Sheets => {
            let p = pdf::PAPERS[options.paper].name;
            format!(
                "Print shop · {p} ({orient}) · {}×{} ({}-up) · {pages} sheets · 1/8\" bleed",
                geo.cols,
                geo.rows,
                geo.per_page()
            )
        }
        Mode::PerCard => {
            format!("Print shop · 2.75 × 3.75 in (1/8\" bleed) · {cards} single-card pages")
        }
        Mode::Package => {
            let p = pdf::PAPERS[options.paper].name;
            format!(
                "Full package (3 PDFs) · {p} ({orient}) {}-up ({pages} sheets) + {cards} single-card pages",
                geo.per_page()
            )
        }
    }
}

fn now_hhmm() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mins = (secs / 60) % 1440;
    format!("{:02}:{:02}", mins / 60, mins % 60)
}

fn nav_icon(route: Route) -> Element {
    match route {
        Route::Sets => rsx! {
            svg { view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "1.5", stroke_linecap: "round", stroke_linejoin: "round",
                rect { x: "2.5", y: "4.5", width: "8", height: "10", rx: "1.5" }
                path { d: "M5.5 2h7A1.5 1.5 0 0 1 14 3.5V11" }
            }
        },
        Route::Order => rsx! {
            svg { view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "1.5", stroke_linecap: "round", stroke_linejoin: "round",
                path { d: "M7 4h7M7 8h7M7 12h7M2.5 3h1v3M2.5 10.5c0-.8 2-.8 2 0 0 .7-2 1.5-2 2.5h2" }
            }
        },
        Route::Style => rsx! {
            svg { view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "1.5", stroke_linecap: "round", stroke_linejoin: "round",
                path { d: "M2.5 4h11M2.5 8h11M2.5 12h11" }
                path { d: "M5 2.5v3M10.5 6.5v3M7 10.5v3" }
            }
        },
        Route::Printing => rsx! {
            svg { view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "1.5", stroke_linecap: "round", stroke_linejoin: "round",
                path { d: "M4.5 6V2.5h7V6M4.5 11.5h-2v-5h11v5h-2" }
                path { d: "M4.5 9.5h7v4h-7z" }
            }
        },
        Route::Files => rsx! {
            svg { view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "1.5", stroke_linecap: "round", stroke_linejoin: "round",
                path { d: "M2 4.5A1.5 1.5 0 0 1 3.5 3h3L8 4.5h4.5A1.5 1.5 0 0 1 14 6v5.5a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 11.5z" }
            }
        },
    }
}

fn icon_close() -> Element {
    rsx! {
        svg { view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "1.5", stroke_linecap: "round", stroke_linejoin: "round",
            path { d: "M4 4l8 8M12 4l-8 8" }
        }
    }
}

fn icon_prev() -> Element {
    rsx! {
        svg { view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "1.5", stroke_linecap: "round", stroke_linejoin: "round",
            path { d: "M10 3.5 5.5 8l4.5 4.5" }
        }
    }
}

fn icon_next() -> Element {
    rsx! {
        svg { view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "1.5", stroke_linecap: "round", stroke_linejoin: "round",
            path { d: "M6 3.5 10.5 8 6 12.5" }
        }
    }
}

/// Root Dioxus component.
pub fn app() -> Element {
    let initial = try_consume_context::<InitialArgs>().unwrap_or_default();

    let mut state = use_signal(move || {
        #[cfg(feature = "desktop")]
        {
            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
            let cache = ImageCache::default();
            let notifier = Notifier::new(tx);
            pipeline::load_set_list(notifier.clone());
            let mut st = AppState::new(cache, notifier, rx);
            if let Some(url) = initial.initial_url.clone() {
                if let Ok((norm, _)) = scrape::normalize_url(&url) {
                    st.urls.push(norm);
                } else {
                    st.urls.push(url);
                }
                st.start_load();
            }
            st
        }
        #[cfg(not(feature = "desktop"))]
        {
            let _ = initial;
            AppState::new()
        }
    });

    #[cfg(feature = "desktop")]
    use_effect(move || {
        let rx = state.write().rx.take();
        if let Some(mut rx) = rx {
            spawn(async move {
                while let Some(msg) = rx.recv().await {
                    state.write().handle_msg(msg);
                }
            });
        }
    });

    let css = embedded_css();
    let s = state.read();
    let route = s.route;
    let menu_open = s.menu_open;
    let activity_open = s.activity_open;
    let has_errors = s.log.iter().any(|l| l.err);
    let pages = s.pages();
    let geo = s.geometry();
    let card_count = s.cards.len();
    let page_count = pages.len();
    let job_title = s.job_title();
    let busy = s.busy();
    let generating = s.generating;
    let (prog_done, prog_total) = s.progress;
    let can_generate = card_count > 0 && !busy && !s.sources_changed();
    let pdf_btn_label = if s.options.variants().len() > 1 { "Generate PDFs" } else { "Generate PDF" };
    let nav_summaries: Vec<(Route, String)> = Route::ALL.iter().map(|&r| (r, s.nav_summary(r))).collect();
    drop(s);

    rsx! {
        style { "{css}" }
        div {
            class: "app",
            tabindex: "0",
            onkeydown: move |e| {
                if e.key() == Key::Escape {
                    let mut st = state.write();
                    if st.list_open {
                        st.list_open = false;
                    } else if st.picker_open {
                        st.picker_open = false;
                        st.sync_sources();
                    } else if st.dialog.is_some() {
                        st.dialog = None;
                    } else if st.activity_open {
                        st.activity_open = false;
                    } else if st.menu_open {
                        st.menu_open = false;
                    } else if st.snack.is_some() {
                        st.snack = None;
                    }
                }
            },
            onclick: move |_| {
                if state.read().list_open {
                    state.write().list_open = false;
                }
            },

            // ---- Top Bar ----
            header { class: "topbar",
                button {
                    class: "btn icon menu-btn",
                    r#type: "button",
                    aria_label: "Open menu",
                    onclick: move |_| state.write().menu_open = true,
                    svg { view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "1.5", stroke_linecap: "round",
                        path { d: "M2.5 4.5h11M2.5 8h11M2.5 11.5h11" }
                    }
                }
                div { class: "brand",
                    img { src: "{mark_data_uri()}", alt: "", width: "20", height: "20" }
                    span { "Pokémon Inserts" }
                }
                div { class: "topbar-title", "{route.label()}" }
                div { class: "job",
                    if card_count > 0 {
                        span { class: "job-title", title: "{job_title}", "{job_title}" }
                        span { class: "pill count-pill num", "{card_count} cards · {page_count} sheets" }
                    } else {
                        span { class: "job-title", "No sets chosen" }
                        span { class: "pill count-pill num", "0 cards" }
                    }
                }
                div { class: "gen",
                    if generating {
                        button {
                            class: "btn primary",
                            r#type: "button",
                            disabled: true,
                            span {
                                class: "gen-fill",
                                style: format!("width:{:.1}%", if prog_total == 0 { 0.0 } else { (prog_done as f32 / prog_total as f32) * 100.0 }),
                            }
                            span { class: "num", "Rendering {prog_done} of {prog_total}" }
                        }
                    } else {
                        button {
                            class: "btn primary",
                            r#type: "button",
                            disabled: !can_generate,
                            title: if card_count == 0 { "Choose at least one set" } else { "" },
                            onclick: move |_| state.write().start_generate(),
                            span { class: "btn-row",
                                svg { view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "1.5", stroke_linecap: "round", stroke_linejoin: "round",
                                    path { d: "M4 1.5h5.5L12.5 4.5v10h-8.5z" }
                                    path { d: "M9.5 1.5v3h3M6 9.5h4.5M6 12h3" }
                                }
                                span { "{pdf_btn_label}" }
                            }
                        }
                    }
                    button {
                        class: "btn icon",
                        r#type: "button",
                        aria_label: "Show activity",
                        title: "Show activity",
                        aria_expanded: "{activity_open}",
                        onclick: move |_| {
                            let mut st = state.write();
                            st.activity_open = !st.activity_open;
                        },
                        svg { view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "1.5", stroke_linecap: "round", stroke_linejoin: "round",
                            path { d: "M1.5 8h3l2-4.5 3 9 2-4.5h3" }
                        }
                        if has_errors {
                            span { class: "act-badge" }
                        }
                    }
                }
            }

            // ---- Left Material Navigation Drawer ----
            nav { class: if menu_open { "drawer open" } else { "drawer" }, aria_label: "Job settings",
                div { class: "drawer-top",
                    div { class: "brand",
                        img { src: "{mark_data_uri()}", alt: "", width: "20", height: "20" }
                        span { "Pokémon Inserts" }
                    }
                    button {
                        class: "btn icon",
                        r#type: "button",
                        aria_label: "Close menu",
                        onclick: move |_| state.write().menu_open = false,
                        {icon_close()}
                    }
                }
                div { class: "nav",
                    for (r, summary) in nav_summaries {
                        a {
                            key: "{r.index()}",
                            class: "nav-item",
                            href: "#",
                            aria_current: if r == route { "page" } else { "false" },
                            onclick: move |e| {
                                e.prevent_default();
                                let mut st = state.write();
                                st.route = r;
                                st.menu_open = false;
                            },
                            {nav_icon(r)}
                            span { class: "label", "{r.label()}" }
                            span { class: "summary", "{summary}" }
                        }
                    }
                }
                div { class: "drawer-foot",
                    {render_pocket_map(state, &pages, &geo, false)}
                    div { class: "version", "v0.5.0" }
                }
            }

            // ---- White Work Sheet ----
            main { class: "sheet",
                div { class: "sheet-inner",
                    {render_title_row(state)}
                    div { class: "work",
                        section { class: "pane", aria_label: "{route.label()} settings",
                            match route {
                                Route::Sets => render_sets_pane(state),
                                Route::Order => render_order_pane(state, &pages, &geo),
                                Route::Style => render_style_pane(state),
                                Route::Printing => render_printing_pane(state, &pages, &geo),
                                Route::Files => render_files_pane(state),
                            }
                        }
                        {render_insert_card(state, &pages)}
                        {render_sheets_card(state, &pages, &geo)}
                    }
                }
            }
        }

        {render_overlays(state, &pages, &geo)}
        {render_snack(state)}
    }
}

fn render_title_row(mut state: Signal<AppState>) -> Element {
    let s = state.read();
    let route = s.route;
    let finding = s.title_finding();
    let busy = s.busy();
    let show_choose = route == Route::Sets;
    let loading_set = s.loading_set;
    drop(s);

    rsx! {
        div { class: "title-row",
            div {
                div { class: "h1-row",
                    h1 { id: "view-title", "{route.label()}" }
                    if loading_set {
                        span { class: "pill warn", "Fetching cards…" }
                    }
                }
                p { class: "sub",
                    span { class: "muted", "{finding}" }
                }
            }
            if show_choose {
                div { class: "title-actions",
                    button {
                        class: "btn",
                        r#type: "button",
                        disabled: busy,
                        onclick: move |_| state.write().picker_open = true,
                        "Choose sets"
                    }
                }
            }
        }
    }
}

fn render_pocket_map(
    mut state: Signal<AppState>,
    pages: &[Vec<Option<usize>>],
    geo: &pdf::Geometry,
    large: bool,
) -> Element {
    let s = state.read();
    let card_count = s.cards.len();
    let page_idx = if pages.is_empty() { 0 } else { s.page_index.min(pages.len() - 1) };
    let total_pages = pages.len();
    let stacked = s.options.stacked();
    let cols = geo.cols.max(1);
    let compact = !large && cols > 3;
    drop(s);

    if card_count == 0 || pages.is_empty() {
        return rsx! {
            div { class: if large { "pmap lg" } else { "pmap" },
                div { class: "pmap-head", span { class: "t", "No sheets yet" } }
                div {
                    class: "pmap-grid",
                    style: "outline-color:transparent",
                    for idx in 0..9 {
                        div { key: "{idx}", class: "pmap-cell empty-pocket", "-" }
                    }
                }
            }
        };
    }

    let pk = &pages[page_idx];
    let note = if stacked {
        format!("Cut & stack: each of {} piles holds {total_pages} inserts in order", pk.len())
    } else {
        "Reading order: left to right, top to bottom".into()
    };

    let grid_style = if cols != 3 {
        let min_px = if large { 42 } else { 26 };
        format!("grid-template-columns: repeat({cols}, minmax({min_px}px, 1fr));")
    } else {
        String::new()
    };

    rsx! {
        div { class: if large { "pmap lg" } else { "pmap" },
            div { class: "pmap-head",
                span { class: "t num", "Sheet {page_idx + 1} of {total_pages}" }
                span { class: "sheet-nav",
                    button {
                        class: "btn icon",
                        r#type: "button",
                        aria_label: "Previous sheet",
                        disabled: page_idx == 0,
                        onclick: move |_| {
                            let mut st = state.write();
                            if st.page_index > 0 {
                                st.page_index -= 1;
                                st.refresh_previews();
                            }
                        },
                        {icon_prev()}
                    }
                    button {
                        class: "btn icon",
                        r#type: "button",
                        aria_label: "Next sheet",
                        disabled: page_idx + 1 >= total_pages,
                        onclick: move |_| {
                            let mut st = state.write();
                            if st.page_index + 1 < total_pages {
                                st.page_index += 1;
                                st.refresh_previews();
                            }
                        },
                        {icon_next()}
                    }
                }
            }
            div {
                class: if cols != 3 { "pmap-grid dyn" } else { "pmap-grid" },
                style: "{grid_style}",
                for (p, slot) in pk.iter().enumerate() {
                    match slot {
                        Some(card_idx) => {
                            let cell_cls = match (p == 0, compact) {
                                (true, true) => "pmap-cell first compact",
                                (true, false) => "pmap-cell first",
                                (false, true) => "pmap-cell compact",
                                (false, false) => "pmap-cell",
                            };
                            rsx! {
                                div { key: "{p}", class: "{cell_cls}",
                                    b { "{card_idx + 1}" }
                                }
                            }
                        }
                        None => rsx! {
                            div {
                                key: "{p}",
                                class: if compact { "pmap-cell empty-pocket compact" } else { "pmap-cell empty-pocket" },
                                "-"
                            }
                        },
                    }
                }
            }
            if large {
                p { class: "pmap-note", "{note}" }
            }
        }
    }
}

fn render_sets_pane(mut state: Signal<AppState>) -> Element {
    let s = state.read();
    let set_list = s.set_list.clone();
    let chosen = s.selected_set_infos();
    let urls = s.urls.clone();
    let url_input = s.url_input.clone();
    let url_error = s.url_error.clone();
    let busy = s.busy();
    let total_cards: usize = if !s.cards.is_empty() {
        s.cards.len()
    } else {
        chosen.iter().map(|x| x.count).sum()
    };
    let set_list_count = s.set_infos().len();
    drop(s);

    let colors = ["var(--chart-1)", "var(--chart-3)", "var(--chart-2)"];

    rsx! {
        div { class: "pane-section",
            h2 { "Chosen sets" }
            div { class: "well",
                match &set_list {
                    SetListState::Loading => rsx! {
                        p { class: "muted", "Fetching set list from Limitless TCG…" }
                        for i in 0..3 {
                            div { key: "{i}", class: "skel-row",
                                span { class: "skel", style: "width:40px" }
                                span { class: "skel", style: "flex:1" }
                                span { class: "skel", style: "width:32px" }
                            }
                        }
                    },
                    SetListState::Failed(err) => rsx! {
                        div { class: "error-box",
                            svg { view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "1.5",
                                circle { cx: "8", cy: "8", r: "6" }
                                path { d: "M8 5v3.5M8 11h0" }
                            }
                            span { "Couldn't reach Limitless TCG ({err}). You can still paste a URL below." }
                            button {
                                class: "btn text",
                                r#type: "button",
                                onclick: move |_| {
                                    #[cfg(feature = "desktop")]
                                    {
                                        let mut st = state.write();
                                        st.set_list = SetListState::Loading;
                                        pipeline::load_set_list(st.notifier.clone());
                                    }
                                },
                                "Retry set list"
                            }
                        }
                    },
                    SetListState::Ready(_) => rsx! {},
                }

                if chosen.is_empty() && urls.is_empty() && matches!(set_list, SetListState::Ready(_)) {
                    div { class: "empty",
                        p { "No sets chosen yet. Choose sets to start a binder." }
                        button {
                            class: "btn",
                            r#type: "button",
                            disabled: busy,
                            onclick: move |_| state.write().picker_open = true,
                            "Choose sets"
                        }
                    }
                } else if !chosen.is_empty() || !urls.is_empty() {
                    for info in &chosen {
                        {
                            let code = info.code.clone();
                            let code_rm = info.code.clone();
                            let name = info.name.clone();
                            let date = info.date_label();
                            let count = info.count;
                            rsx! {
                                div { key: "{code}", class: "set-row",
                                    span { class: "code", "{code}" }
                                    span { class: "name",
                                        "{name}"
                                        if !date.is_empty() {
                                            span { class: "date num", "{date}" }
                                        }
                                    }
                                    span { class: "count", "{count}" }
                                    button {
                                        class: "btn icon danger",
                                        r#type: "button",
                                        disabled: busy,
                                        aria_label: "Remove {name}",
                                        onclick: move |_| {
                                            let mut st = state.write();
                                            st.selected.remove(&code_rm);
                                            st.snack = Some(Snack {
                                                msg: format!("Removed {name}"),
                                                err: false,
                                                undo_code: Some(code_rm.clone()),
                                                retry_load: false,
                                            });
                                            st.sync_sources();
                                        },
                                        {icon_close()}
                                    }
                                }
                            }
                        }
                    }

                    for (idx, u) in urls.iter().enumerate() {
                        div { key: "url-{idx}", class: "url-row",
                            span { class: "code", "URL" }
                            span { class: "name", title: "{u}", "{u}" }
                            button {
                                class: "btn icon danger",
                                r#type: "button",
                                disabled: busy,
                                aria_label: "Remove URL",
                                onclick: move |_| {
                                    let mut st = state.write();
                                    if idx < st.urls.len() {
                                        st.urls.remove(idx);
                                    }
                                    st.sync_sources();
                                },
                                {icon_close()}
                            }
                        }
                    }

                    div { class: "total-row",
                        span { "Total" }
                        span { class: "num", "{total_cards} cards" }
                    }

                    if chosen.len() > 1 && chosen.iter().all(|c| c.count > 0) {
                        {
                            let sum: usize = chosen.iter().map(|c| c.count).sum();
                            rsx! {
                                div { class: "share",
                                    for (i, c) in chosen.iter().enumerate() {
                                        span {
                                            key: "{c.code}",
                                            style: format!("flex:{} 0 0;background:{}", c.count, colors.get(i).copied().unwrap_or("var(--chart-muted)")),
                                        }
                                    }
                                }
                                div { class: "legend",
                                    for (i, c) in chosen.iter().enumerate() {
                                        {
                                            let pct = (c.count as f64 / sum.max(1) as f64) * 100.0;
                                            let bg = colors.get(i).copied().unwrap_or("var(--chart-muted)");
                                            rsx! {
                                                span { key: "lg-{c.code}",
                                                    i { style: "background:{bg}" }
                                                    "{c.code} "
                                                    span { class: "num", "{c.count}" }
                                                    " · "
                                                    span { class: "num", "{pct:.1}%" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    div { class: "status-line",
                        if set_list_count > 0 {
                            span { class: "pill pos", "Set list loaded · {set_list_count} sets" }
                        } else {
                            span {}
                        }
                        button {
                            class: "btn text sm",
                            r#type: "button",
                            disabled: busy,
                            onclick: move |_| {
                                let mut st = state.write();
                                st.selected.clear();
                                st.urls.clear();
                                st.clear_loaded_cards();
                            },
                            "Clear all"
                        }
                    }
                }
            }
        }

        div { class: "pane-section",
            h2 { "Add by link" }
            div { class: "well",
                div { class: "field",
                    label { class: "visually-hidden", r#for: "url", "Limitless TCG URL" }
                    div { class: "inline-field",
                        div { class: if url_error.is_some() { "ctl tall invalid" } else { "ctl tall" },
                            input {
                                id: "url",
                                r#type: "url",
                                disabled: busy,
                                placeholder: "Paste a Limitless TCG set or search URL",
                                value: "{url_input}",
                                oninput: move |e| {
                                    let mut st = state.write();
                                    st.url_input = e.value();
                                    st.url_error = None;
                                },
                                onkeydown: move |e| {
                                    if e.key() == Key::Enter {
                                        e.prevent_default();
                                        state.write().add_url_from_input();
                                    }
                                },
                            }
                        }
                        button {
                            class: "btn",
                            r#type: "button",
                            disabled: busy,
                            onclick: move |_| state.write().add_url_from_input(),
                            "Add set"
                        }
                    }
                    if let Some(ref err) = url_error {
                        p { class: "helper error", "{err}" }
                    } else {
                        p { class: "helper", "For example limitlesstcg.com/cards/DLR or limitlesstcg.com/cards?q=pikachu" }
                    }
                }
            }
        }
    }
}

fn render_order_pane(mut state: Signal<AppState>, pages: &[Vec<Option<usize>>], geo: &pdf::Geometry) -> Element {
    let s = state.read();
    let sort_by = s.sort.by;
    let newest_first = s.sort.newest_first;
    let cut_stack = s.options.cut_stack;
    let duplex = s.options.duplex();
    let is_per_card = s.options.mode == Mode::PerCard;
    let can_stack = !duplex && !is_per_card;
    let chosen = s.selected_set_infos();
    let newest_helper = if chosen.len() > 1 {
        let first_name = if newest_first { &chosen[0].name } else { &chosen[chosen.len() - 1].name };
        if newest_first {
            format!("{first_name} prints first")
        } else {
            format!("{first_name} would print first")
        }
    } else {
        "Puts the latest release at the front (promos sort at the end of their era)".to_string()
    };
    let stack_helper = if can_stack {
        "Cut the whole stack at once, then stack piles left-to-right, top-to-bottom — cards come out in order."
    } else if duplex {
        "Not available with double-sided binder pages (each sheet is one binder page)."
    } else {
        "Not needed with one card per page."
    };
    drop(s);

    rsx! {
        div { class: "pane-section",
            h2 { "Print order" }
            div { class: "well",
                div { class: "field",
                    label { r#for: "sort", "Sort by" }
                    div { class: "ctl select",
                        select {
                            id: "sort",
                            value: "{sort_by.label()}",
                            onchange: move |e| {
                                let v = e.value();
                                if let Some(by) = SortBy::ALL.into_iter().find(|b| b.label() == v) {
                                    let mut st = state.write();
                                    st.sort.by = by;
                                    st.resort();
                                    st.refresh_previews();
                                }
                            },
                            for by in SortBy::ALL {
                                option { key: "{by.label()}", value: "{by.label()}", selected: by == sort_by, "{by.label()}" }
                            }
                        }
                    }
                }
                label { class: "switch-row",
                    span { class: "txt",
                        span { class: "t", "Newest sets first" }
                        span { class: "d small", style: "display:block", "{newest_helper}" }
                    }
                    input {
                        class: "toggle",
                        r#type: "checkbox",
                        checked: newest_first,
                        onchange: move |e| {
                            let mut st = state.write();
                            st.sort.newest_first = e.checked();
                            st.resort();
                            st.refresh_previews();
                        },
                    }
                }
                label { class: if can_stack { "switch-row" } else { "switch-row disabled" },
                    span { class: "txt",
                        span { class: "t", "Cut & stack order" }
                        span { class: "d small", style: "display:block", "{stack_helper}" }
                    }
                    input {
                        class: "toggle",
                        r#type: "checkbox",
                        disabled: !can_stack,
                        checked: cut_stack && can_stack,
                        onchange: move |e| {
                            let mut st = state.write();
                            st.options.cut_stack = e.checked();
                            st.refresh_previews();
                        },
                    }
                }
            }
        }
        div { class: "pane-section",
            h2 { "Pocket map" }
            {render_pocket_map(state, pages, geo, true)}
        }
    }
}

fn render_style_pane(mut state: Signal<AppState>) -> Element {
    let s = state.read();
    let style = s.settings.style;
    let blur = s.settings.blur.round() as i32;
    let show_name = s.settings.show_name;
    let show_set = s.settings.show_set;
    let set_label = s.settings.set_label;
    let example_card = s.cards.get(s.preview_index).cloned();
    drop(s);

    let pct = (blur as f32 / 60.0) * 100.0;
    let style_desc = match style {
        Style::Art => "Blurred card art with the number on top.",
        Style::PrinterFriendly => "White insert with an outline, number and name. Uses very little ink.",
    };

    rsx! {
        div { class: "pane-section",
            h2 { "Style" }
            div { class: "well",
                div { class: "seg", role: "radiogroup", aria_label: "Insert style",
                    button {
                        r#type: "button",
                        role: "radio",
                        aria_checked: "{style == Style::Art}",
                        onclick: move |_| {
                            let mut st = state.write();
                            st.settings.style = Style::Art;
                            st.refresh_previews();
                        },
                        "Full art"
                    }
                    button {
                        r#type: "button",
                        role: "radio",
                        aria_checked: "{style == Style::PrinterFriendly}",
                        onclick: move |_| {
                            let mut st = state.write();
                            st.settings.style = Style::PrinterFriendly;
                            st.refresh_previews();
                        },
                        "Printer-friendly"
                    }
                }
                p { class: "helper", "{style_desc}" }
            }
        }

        div { class: "pane-section",
            h2 { "Insert look" }
            div { class: "well",
                div { class: "field",
                    div { class: "range-head",
                        label { class: "label", r#for: "blur", "Background blur" }
                        span { class: "num", "{blur} px" }
                    }
                    div { class: "range",
                        span { class: "range-track" }
                        span { class: "range-fill", style: "width:calc((100% - 20px) * {pct / 100.0})" }
                        input {
                            id: "blur",
                            r#type: "range",
                            min: "0",
                            max: "60",
                            step: "1",
                            disabled: style != Style::Art,
                            value: "{blur}",
                            oninput: move |e| {
                                if let Ok(v) = e.value().parse::<f32>() {
                                    let mut st = state.write();
                                    st.settings.blur = v;
                                    st.refresh_previews();
                                }
                            },
                        }
                    }
                    div { class: "range-ends",
                        span { "0 (sharp)" }
                        span { "60 px" }
                    }
                }

                label { class: "switch-row",
                    span { class: "txt",
                        span { class: "t", "Show card name" }
                        span { class: "d small", style: "display:block", "Printed under the number" }
                    }
                    input {
                        class: "toggle",
                        r#type: "checkbox",
                        checked: show_name,
                        onchange: move |e| {
                            let mut st = state.write();
                            st.settings.show_name = e.checked();
                            st.refresh_previews();
                        },
                    }
                }

                label { class: "switch-row",
                    span { class: "txt",
                        span { class: "t", "Show set name" }
                        span { class: "d small", style: "display:block", "Printed near the insert's foot" }
                    }
                    input {
                        class: "toggle",
                        r#type: "checkbox",
                        checked: show_set,
                        onchange: move |e| {
                            let mut st = state.write();
                            st.settings.show_set = e.checked();
                            st.refresh_previews();
                        },
                    }
                }

                if show_set {
                    div { class: "radio-stack",
                        for (val, label, fallback) in [
                            (SetLabel::Code, "Abbreviation", "JTG"),
                            (SetLabel::Name, "Full name", "Journey Together"),
                            (SetLabel::Both, "Both", "JTG - Journey Together"),
                        ] {
                            {
                                let example = example_card.as_ref().map(|c| val.text(c)).unwrap_or_else(|| fallback.to_string());
                                rsx! {
                                    label { key: "{label}", class: "radio-row",
                                        input {
                                            r#type: "radio",
                                            name: "set_label",
                                            checked: set_label == val,
                                            onchange: move |_| {
                                                let mut st = state.write();
                                                st.settings.set_label = val;
                                                st.refresh_previews();
                                            },
                                        }
                                        span {
                                            "{label} "
                                            span { class: "muted small", "({example})" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn render_printing_pane(mut state: Signal<AppState>, pages: &[Vec<Option<usize>>], geo: &pdf::Geometry) -> Element {
    let s = state.read();
    let opts = s.options;
    let card_count = s.cards.len();
    let summary = printing_summary_line(&opts, geo, card_count, pages.len());
    drop(s);

    let orient = if geo.page_w > geo.page_h { "landscape" } else { "portrait" };
    let paper_name = pdf::PAPERS[opts.paper].name;

    rsx! {
        div { class: "pane-section",
            h2 { "Output" }
            div { class: "well",
                div { class: "seg wrap", role: "radiogroup", aria_label: "Output mode",
                    for (m, label) in [
                        (Mode::Home, "Home"),
                        (Mode::Sheets, "Sheets"),
                        (Mode::PerCard, "Per card"),
                        (Mode::Package, "Full package"),
                    ] {
                        button {
                            key: "{label}",
                            r#type: "button",
                            role: "radio",
                            aria_checked: "{opts.mode == m}",
                            onclick: move |_| {
                                let mut st = state.write();
                                st.options.mode = m;
                                st.refresh_previews();
                            },
                            "{label}"
                        }
                    }
                }
                p { class: "helper", "{summary}" }
            }
        }

        div { class: "pane-section",
            h2 { "Sheet" }
            div { class: "well",
                match opts.mode {
                    Mode::Home => rsx! {
                        div { class: "field",
                            span { class: "label", "Paper" }
                            p { class: "muted", "Letter 8.5 × 11 in (3 × 3)" }
                        }
                        div { class: "seg", role: "radiogroup", aria_label: "Sidedness", style: "margin-top:8px",
                            button {
                                r#type: "button",
                                role: "radio",
                                aria_checked: "{!opts.double_sided}",
                                onclick: move |_| {
                                    let mut st = state.write();
                                    st.options.double_sided = false;
                                    st.refresh_previews();
                                },
                                "Single-sided"
                            }
                            button {
                                r#type: "button",
                                role: "radio",
                                aria_checked: "{opts.double_sided}",
                                onclick: move |_| {
                                    let mut st = state.write();
                                    st.options.double_sided = true;
                                    st.refresh_previews();
                                },
                                "Double-sided"
                            }
                        }
                        p { class: "helper",
                            if opts.double_sided {
                                "Each sheet makes one 9-pocket binder page: cards 1–9 on the front, 10–18 on the back. Print double-sided, flip on long edge, at 100% / actual size."
                            } else {
                                "Print at 100% / actual size."
                            }
                        }
                        label { class: "switch-row",
                            span { class: "txt",
                                span { class: "t", "No horizontal gap" }
                                span { class: "d small", style: "display:block", "Columns touch — one cut separates them" }
                            }
                            input {
                                class: "toggle",
                                r#type: "checkbox",
                                checked: opts.spacing.no_h_gap,
                                onchange: move |e| {
                                    let mut st = state.write();
                                    st.options.spacing.no_h_gap = e.checked();
                                    st.refresh_previews();
                                },
                            }
                        }
                        label { class: "switch-row",
                            span { class: "txt",
                                span { class: "t", "No vertical gap" }
                                span { class: "d small", style: "display:block", "Rows touch — one cut separates them" }
                            }
                            input {
                                class: "toggle",
                                r#type: "checkbox",
                                checked: opts.spacing.no_v_gap,
                                onchange: move |e| {
                                    let mut st = state.write();
                                    st.options.spacing.no_v_gap = e.checked();
                                    st.refresh_previews();
                                },
                            }
                        }
                    },
                    Mode::Sheets | Mode::Package => {
                        let gutter_title = if opts.mode == Mode::Package {
                            "Preview without gutters"
                        } else {
                            "No gutters (shared cuts)"
                        };
                        let other_gutter = if opts.no_gutter { "with gutters" } else { "without gutters" };
                        rsx! {
                            if opts.mode == Mode::Package {
                                p { class: "helper", style: "margin-bottom:8px",
                                    "Exports three PDFs: imposed sheets with gutters, imposed sheets without gutters, and one card per page."
                                }
                            }
                            div { class: "field",
                                label { r#for: "sheet-size", "Sheet size" }
                                div { class: "ctl select",
                                    select {
                                        id: "sheet-size",
                                        value: "{paper_name}",
                                        onchange: move |e| {
                                            let name = e.value();
                                            if let Some(i) = pdf::PAPERS.iter().position(|p| p.name == name) {
                                                let mut st = state.write();
                                                st.options.paper = i;
                                                st.refresh_previews();
                                            }
                                        },
                                        for (i, p) in pdf::PAPERS.iter().enumerate() {
                                            option { key: "{p.name}", value: "{p.name}", selected: i == opts.paper, "{p.name}" }
                                        }
                                    }
                                }
                                p { class: "helper", "{geo.cols} × {geo.rows} = {geo.per_page()} cards per sheet ({orient})." }
                            }
                            label { class: "switch-row",
                                span { class: "txt",
                                    span { class: "t", "{gutter_title}" }
                                    span { class: "d small", style: "display:block", "Neighbouring cards share a trim line (one cut instead of two). Bleed stays on the outer edges." }
                                }
                                input {
                                    class: "toggle",
                                    r#type: "checkbox",
                                    checked: opts.no_gutter,
                                    onchange: move |e| {
                                        let mut st = state.write();
                                        st.options.no_gutter = e.checked();
                                        st.refresh_previews();
                                    },
                                }
                            }
                            if opts.mode == Mode::Sheets {
                                label { class: "switch-row",
                                    span { class: "txt",
                                        span { class: "t", "Also export a version {other_gutter}" }
                                        span { class: "d small", style: "display:block", "Two PDFs, so the shop can pick" }
                                    }
                                    input {
                                        class: "toggle",
                                        r#type: "checkbox",
                                        checked: opts.both_gutters,
                                        onchange: move |e| {
                                            let mut st = state.write();
                                            st.options.both_gutters = e.checked();
                                        },
                                    }
                                }
                            }
                        }
                    },
                    Mode::PerCard => rsx! {
                        div { class: "field",
                            span { class: "label", "Card page size" }
                            p { class: "helper",
                                "Each page is one 2.5 × 3.5\" card plus 1/8\" bleed (2.75 × 3.75\"), with TrimBox and BleedBox set. This is what online card printers usually ask for."
                            }
                        }
                    },
                }
            }
        }

        if opts.mode != Mode::Home {
            div { class: "pane-section",
                h2 { "Marks" }
                div { class: "well",
                    label { class: "switch-row",
                        span { class: "txt",
                            span { class: "t", "Crop marks" }
                            span { class: "d small", style: "display:block", "Short lines at each trim edge" }
                        }
                        input {
                            class: "toggle",
                            r#type: "checkbox",
                            checked: opts.marks.crop,
                            onchange: move |e| state.write().options.marks.crop = e.checked(),
                        }
                    }
                    if opts.mode != Mode::PerCard {
                        label { class: "switch-row",
                            span { class: "txt",
                                span { class: "t", "Registration targets" }
                                span { class: "d small", style: "display:block", "Targets for lining up the colour plates" }
                            }
                            input {
                                class: "toggle",
                                r#type: "checkbox",
                                checked: opts.marks.registration,
                                onchange: move |e| state.write().options.marks.registration = e.checked(),
                            }
                        }
                        label { class: "switch-row",
                            span { class: "txt",
                                span { class: "t", "CMYK color bar" }
                                span { class: "d small", style: "display:block", "Solids, overprints, 50% tints, and K ramp" }
                            }
                            input {
                                class: "toggle",
                                r#type: "checkbox",
                                checked: opts.marks.color_bars,
                                onchange: move |e| state.write().options.marks.color_bars = e.checked(),
                            }
                        }
                        label { class: "switch-row",
                            span { class: "txt",
                                span { class: "t", "Slug line (job info)" }
                                span { class: "d small", style: "display:block", "Job name, sheet number, trim/bleed and date outside the trim" }
                            }
                            input {
                                class: "toggle",
                                r#type: "checkbox",
                                checked: opts.marks.slug,
                                onchange: move |e| state.write().options.marks.slug = e.checked(),
                            }
                        }
                        p { class: "helper", style: "margin-top:8px",
                            "Cards are square-cut with 1/8\" bleed. Images are tagged sRGB with an output intent; the printer's RIP converts to CMYK."
                        }
                    }
                }
            }
        }

        div { class: "pane-section only-rail",
            h2 { "Pocket map" }
            {render_pocket_map(state, pages, geo, true)}
        }
    }
}

fn render_files_pane(mut state: Signal<AppState>) -> Element {
    let s = state.read();
    let out_root = s.out_root.clone();
    let save_pngs = s.save_pngs;
    let card_count = s.cards.len();
    let last_export = s.last_export.clone();
    drop(s);

    let fm = platform::file_manager_name();

    rsx! {
        div { class: "pane-section",
            h2 { "Save to" }
            div { class: "well",
                div { class: "field",
                    label { r#for: "outdir", "Folder" }
                    div { class: "inline-field",
                        div { class: "ctl tall",
                            input { id: "outdir", readonly: true, value: "{out_root.display()}" }
                        }
                        button {
                            class: "btn",
                            r#type: "button",
                            onclick: move |_| {
                                let current = state.read().out_root.clone();
                                if let Some(dir) = platform::pick_folder(&current) {
                                    let mut st = state.write();
                                    st.out_root = dir;
                                    st.toast("Save folder changed", false);
                                }
                            },
                            "Change…"
                        }
                    }
                }
                label { class: "switch-row",
                    span { class: "txt",
                        span { class: "t", "Also save each insert as a PNG" }
                        span { class: "d small", style: "display:block", "{card_count} PNG files beside the PDF" }
                    }
                    input {
                        class: "toggle",
                        r#type: "checkbox",
                        checked: save_pngs,
                        onchange: move |e| state.write().save_pngs = e.checked(),
                    }
                }
            }
        }

        div { class: "pane-section",
            h2 { "Last export" }
            div { class: "well",
                match last_export {
                    None => rsx! {
                        div { class: "empty",
                            p { "No PDF yet. Generate PDF to save one here." }
                        }
                    },
                    Some(le) => {
                        let first = le.files.first().cloned();
                        let many = le.files.len() > 1;
                        rsx! {
                            for f in &le.files {
                                {
                                    let name = f.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
                                    let path_open = f.clone();
                                    rsx! {
                                        div { key: "{f.display()}", class: "file-row",
                                            span { style: "min-width:0",
                                                span { class: "mono", style: "display:block;overflow:hidden;text-overflow:ellipsis", "{name}" }
                                                span { class: "meta num", "{le.pages} pages · {le.sheet} · {le.date}" }
                                            }
                                            if many {
                                                button {
                                                    class: "btn text sm",
                                                    r#type: "button",
                                                    onclick: move |_| platform::open_path(&path_open),
                                                    "Open"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if let Some(first_path) = first {
                                {
                                    let open_p = first_path.clone();
                                    let reveal_p = first_path.clone();
                                    rsx! {
                                        div { class: "inline-field", style: "margin-top:8px",
                                            if !many {
                                                button {
                                                    class: "btn",
                                                    r#type: "button",
                                                    onclick: move |_| platform::open_path(&open_p),
                                                    "Open PDF"
                                                }
                                            }
                                            button {
                                                class: "btn",
                                                r#type: "button",
                                                onclick: move |_| platform::reveal_path(&reveal_p),
                                                "Show in {fm}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn render_insert_card(mut state: Signal<AppState>, pages: &[Vec<Option<usize>>]) -> Element {
    let s = state.read();
    if s.cards.is_empty() {
        let msg = if s.loading_set { "Loading cards from Limitless TCG…" } else { "Choose a set to preview an insert." };
        return rsx! {
            section { class: "card", id: "insert-card", aria_labelledby: "insert-title",
                div { class: "card-head", h2 { id: "insert-title", "Insert" } }
                div { class: "preview-state", style: "flex:1;aspect-ratio:auto;margin-top:12px",
                    p { "{msg}" }
                }
            }
        };
    }

    let idx = s.preview_index.min(s.cards.len() - 1);
    let count = s.cards.len();
    let card = s.cards[idx].clone();
    let list_open = s.list_open;
    let preview_uri = s.preview_uri.clone();
    let frame = s.frame();
    let (fw, fh) = frame.size();
    let blur = s.settings.blur.round() as i32;
    let is_art = s.settings.style == Style::Art;
    let cards_list: Vec<(usize, String, String)> = if list_open {
        s.cards.iter().enumerate().map(|(i, c)| (i, c.display_number(), c.label())).collect()
    } else {
        Vec::new()
    };
    drop(s);

    let (sheet_no, pocket_no) = pages
        .iter()
        .enumerate()
        .find_map(|(si, pk)| pk.iter().position(|x| *x == Some(idx)).map(|pi| (si + 1, pi + 1)))
        .unwrap_or((1, 1));

    rsx! {
        section { class: "card", id: "insert-card", aria_labelledby: "insert-title",
            div { class: "card-head", h2 { id: "insert-title", "Insert" } }

            div { class: "card-step",
                button {
                    class: "btn icon",
                    r#type: "button",
                    aria_label: "Previous card",
                    disabled: idx == 0,
                    onclick: move |_| {
                        let mut st = state.write();
                        if st.preview_index > 0 {
                            st.preview_index -= 1;
                            st.refresh_previews();
                        }
                    },
                    {icon_prev()}
                }
                div {
                    class: "selector",
                    onclick: move |e| e.stop_propagation(),
                    button {
                        class: "picker-btn",
                        r#type: "button",
                        aria_haspopup: "listbox",
                        aria_expanded: "{list_open}",
                        onclick: move |_| {
                            let mut st = state.write();
                            st.list_open = !st.list_open;
                        },
                        span { class: "thumb-mini", "{card.display_number()}" }
                        span { class: "lab", "{card.label()}" }
                    }
                    if list_open {
                        div { class: "listbox", role: "listbox", aria_label: "Cards",
                            for (i, num, label) in cards_list {
                                div {
                                    key: "{i}",
                                    class: "opt",
                                    role: "option",
                                    aria_selected: "{i == idx}",
                                    onclick: move |_| {
                                        let mut st = state.write();
                                        st.preview_index = i;
                                        st.list_open = false;
                                        st.refresh_previews();
                                    },
                                    span { class: "thumb-mini", "{num}" }
                                    span { class: "lab", "{label}" }
                                }
                            }
                        }
                    }
                }
                button {
                    class: "btn icon",
                    r#type: "button",
                    aria_label: "Next card",
                    disabled: idx + 1 >= count,
                    onclick: move |_| {
                        let mut st = state.write();
                        if st.preview_index + 1 < count {
                            st.preview_index += 1;
                            st.refresh_previews();
                        }
                    },
                    {icon_next()}
                }
            }

            div { class: "preview-well",
                match preview_uri {
                    Some(uri) => rsx! {
                        div { class: "insert", style: "aspect-ratio: {fw} / {fh};",
                            img { class: "insert-img", src: "{uri}", alt: "{card.label()}" }
                            if frame == Frame::Bleed {
                                div { class: "trim bleed-exact" }
                            }
                        }
                    },
                    None => rsx! {
                        div { class: "preview-state", style: "aspect-ratio: {fw} / {fh};",
                            p { "Rendering insert…" }
                        }
                    },
                }
            }

            div { class: "notes",
                if frame == Frame::Bleed {
                    p { class: "small muted", "Dashed line = trim. Everything outside it is bleed." }
                } else {
                    p { class: "small muted", "Rounded corners for home printing (2.5 × 3.5 in)." }
                }
                if is_art {
                    p { class: "small muted", "Background blur {blur} px" }
                } else {
                    p { class: "small muted", "Printer-friendly outline" }
                }
            }

            dl { class: "kv",
                div { dt { "Card" } dd { class: "mono", "{card.set_code} {card.display_number()}" } }
                div { dt { "Name" } dd { "{card.name}" } }
                div { dt { "Set" } dd { "{card.set_name}" } }
                div { dt { "Lands in" } dd { class: "num", "Sheet {sheet_no}, pocket {pocket_no}" } }
            }

            div { class: "card-foot",
                button {
                    class: "btn",
                    r#type: "button",
                    onclick: move |_| state.write().dialog = Some(ActiveDialog::Enlarge(idx)),
                    "View larger"
                }
            }
        }
    }
}

fn render_page_html(
    mut state: Signal<AppState>,
    pages: &[Vec<Option<usize>>],
    geo: &pdf::Geometry,
    si: usize,
    interactive: bool,
) -> Element {
    let s = state.read();
    let pk = &pages[si];
    let w = geo.page_w;
    let h = geo.page_h;
    let rounded = s.options.rounded();
    let show_marks = s.options.print_shop();
    let slug_text = format!("{} · sheet {} of {}", s.job_title(), si + 1, pages.len());

    #[derive(Clone)]
    struct CellView {
        cell_idx: usize,
        card_idx: Option<usize>,
        clip_style: String,
        img_style: String,
        trim_style: String,
        thumb_uri: Option<String>,
        num: String,
        set_code: String,
        label: String,
    }

    let mut cells = Vec::with_capacity(geo.cells.len());
    for (ci, c) in geo.cells.iter().enumerate() {
        let [cx, cy, cw, ch] = c.clip;
        let radius_pct_x = if rounded { (pdf::CORNER_RADIUS / cw) * 100.0 } else { 0.0 };
        let radius_pct_y = if rounded { (pdf::CORNER_RADIUS / ch) * 100.0 } else { 0.0 };
        let clip_style = format!(
            "left:{:.3}%;top:{:.3}%;width:{:.3}%;height:{:.3}%;{}",
            (cx / w) * 100.0,
            (cy / h) * 100.0,
            (cw / w) * 100.0,
            (ch / h) * 100.0,
            if rounded {
                format!("border-radius:{radius_pct_x:.2}% / {radius_pct_y:.2}%;")
            } else {
                String::new()
            }
        );

        let [ix, iy, iw, ih] = c.image;
        let img_style = format!(
            "left:{:.3}%;top:{:.3}%;width:{:.3}%;height:{:.3}%;",
            ((ix - cx) / cw) * 100.0,
            ((iy - cy) / ch) * 100.0,
            (iw / cw) * 100.0,
            (ih / ch) * 100.0,
        );

        let [tx, ty, tw, th] = c.trim;
        let trim_style = format!(
            "left:{:.3}%;top:{:.3}%;width:{:.3}%;height:{:.3}%;",
            ((tx - cx) / cw) * 100.0,
            ((ty - cy) / ch) * 100.0,
            (tw / cw) * 100.0,
            (th / ch) * 100.0,
        );

        let card_idx = pk.get(ci).copied().flatten();
        let (thumb_uri, num, set_code, label) = if let Some(idx) = card_idx {
            let card = &s.cards[idx];
            (
                if interactive { s.thumbs.get(&card.key()).cloned() } else { None },
                card.display_number(),
                card.set_code.clone(),
                card.label(),
            )
        } else {
            (None, String::new(), String::new(), String::new())
        };

        cells.push(CellView {
            cell_idx: ci,
            card_idx,
            clip_style,
            img_style,
            trim_style,
            thumb_uri,
            num,
            set_code,
            label,
        });
    }

    let marks = if interactive && show_marks { geo.marks.clone() } else { Vec::new() };
    let slug = if interactive && show_marks { geo.slug } else { None };
    drop(s);

    rsx! {
        div { class: "page", style: "aspect-ratio: {w} / {h}; overflow: hidden;",
            for cell in cells {
                match cell.card_idx {
                    None => rsx! {
                        div { key: "empty-{cell.cell_idx}", class: "mini empty-pocket", style: "{cell.clip_style}",
                            if interactive { span { "-" } }
                        }
                    },
                    Some(card_idx) => {
                        if interactive {
                            rsx! {
                                button {
                                    key: "cell-{cell.cell_idx}",
                                    class: "mini",
                                    r#type: "button",
                                    style: "{cell.clip_style}",
                                    title: "{cell.label}",
                                    aria_label: "View {cell.label} larger",
                                    onclick: move |_| {
                                        let mut st = state.write();
                                        st.preview_index = card_idx;
                                        st.refresh_previews();
                                        st.dialog = Some(ActiveDialog::Enlarge(card_idx));
                                    },
                                    if let Some(uri) = cell.thumb_uri {
                                        img { class: "mini-img", src: "{uri}", style: "{cell.img_style}", alt: "{cell.label}" }
                                    } else {
                                        b { "{cell.num}" }
                                        span { "{cell.set_code}" }
                                    }
                                    if !rounded {
                                        div { class: "mini-trim", style: "{cell.trim_style}" }
                                    }
                                }
                            }
                        } else {
                            rsx! {
                                div { key: "cell-{cell.cell_idx}", class: "mini", style: "{cell.clip_style}" }
                            }
                        }
                    }
                }
            }

            if !marks.is_empty() {
                svg { class: "page-marks", view_box: "0 0 {w} {h}",
                    for (mi, m) in marks.iter().enumerate() {
                        match *m {
                            Mark::Line { from, to } => rsx! {
                                line {
                                    key: "m-{mi}",
                                    x1: "{from.0}", y1: "{from.1}",
                                    x2: "{to.0}", y2: "{to.1}",
                                    stroke: "#131416",
                                    stroke_width: "1",
                                }
                            },
                            Mark::Target { cx, cy, r } => rsx! {
                                g { key: "m-{mi}",
                                    circle { cx: "{cx}", cy: "{cy}", r: "{r}", fill: "none", stroke: "#131416", stroke_width: "1" }
                                    line { x1: "{cx - r * 1.5}", y1: "{cy}", x2: "{cx + r * 1.5}", y2: "{cy}", stroke: "#131416", stroke_width: "1" }
                                    line { x1: "{cx}", y1: "{cy - r * 1.5}", x2: "{cx}", y2: "{cy + r * 1.5}", stroke: "#131416", stroke_width: "1" }
                                }
                            },
                            Mark::Patch { rect, cmyk } => {
                                let ch = |v: f32| ((1.0 - v) * (1.0 - cmyk[3]) * 255.0).round() as u8;
                                let fill = format!("rgb({}, {}, {})", ch(cmyk[0]), ch(cmyk[1]), ch(cmyk[2]));
                                rsx! {
                                    rect {
                                        key: "m-{mi}",
                                        x: "{rect[0]}", y: "{rect[1]}",
                                        width: "{rect[2]}", height: "{rect[3]}",
                                        fill: "{fill}",
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if let Some((sx, sy)) = slug {
                span {
                    class: "slug",
                    style: "left:{(sx / w) * 100.0:.3}%;top:{(sy / h) * 100.0:.3}%;font-size:9px;",
                    "{slug_text}"
                }
            }
        }
    }
}

fn render_sheets_card(mut state: Signal<AppState>, pages: &[Vec<Option<usize>>], geo: &pdf::Geometry) -> Element {
    let s = state.read();
    if s.cards.is_empty() || pages.is_empty() {
        return rsx! {
            section { class: "card", id: "sheets-card", aria_labelledby: "sheets-title",
                div { class: "card-head", h2 { id: "sheets-title", "Sheets" } }
                div { class: "preview-state", style: "flex:1;aspect-ratio:auto;margin-top:12px",
                    p { "Choose a set to lay out sheets." }
                }
            }
        };
    }

    let total = pages.len();
    let si = s.page_index.min(total - 1);
    let page_tab = s.page_tab;
    let duplex = s.options.duplex();
    let noun = if s.options.mode == Mode::Sheets || s.options.mode == Mode::Package { "Sheet" } else { "Page" };
    let mut nav_label = format!("{noun} {} of {total}", si + 1);
    if duplex {
        let side = if si % 2 == 0 { "front" } else { "back" };
        nav_label.push_str(&format!(" · sheet {}, {side}", si / 2 + 1));
    }

    let pk = &pages[si];
    let filled = pk.iter().filter(|x| x.is_some()).count();
    let capacity = geo.per_page();
    let empty_count = capacity.saturating_sub(filled);
    let summary = printing_summary_line(&s.options, geo, s.cards.len(), total);
    let cards_range = {
        let idxs: Vec<usize> = pk.iter().flatten().copied().collect();
        if idxs.is_empty() {
            "—".to_string()
        } else if idxs.windows(2).all(|w| w[1] == w[0] + 1) {
            let first = &s.cards[idxs[0]];
            let last = &s.cards[*idxs.last().unwrap()];
            if idxs.len() == 1 {
                format!("{} {}", first.set_code, first.display_number())
            } else {
                format!("{} {} – {} {}", first.set_code, first.display_number(), last.set_code, last.display_number())
            }
        } else {
            "Mixed (cut & stack / duplex)".to_string()
        }
    };
    drop(s);

    rsx! {
        section { class: "card", id: "sheets-card", aria_labelledby: "sheets-title",
            div { class: "card-head",
                h2 { id: "sheets-title", "Sheets" }
                span { class: "sheet-nav",
                    button {
                        class: "btn icon",
                        r#type: "button",
                        aria_label: "Previous sheet",
                        disabled: si == 0,
                        onclick: move |_| {
                            let mut st = state.write();
                            if st.page_index > 0 {
                                st.page_index -= 1;
                                st.refresh_previews();
                            }
                        },
                        {icon_prev()}
                    }
                    span { class: "mono", "{nav_label}" }
                    button {
                        class: "btn icon",
                        r#type: "button",
                        aria_label: "Next sheet",
                        disabled: si + 1 >= total,
                        onclick: move |_| {
                            let mut st = state.write();
                            if st.page_index + 1 < total {
                                st.page_index += 1;
                                st.refresh_previews();
                            }
                        },
                        {icon_next()}
                    }
                }
            }

            div { class: "tabs", role: "tablist", aria_label: "Sheet view",
                button {
                    r#type: "button",
                    role: "tab",
                    aria_selected: "{page_tab == PageTab::Sheet}",
                    onclick: move |_| state.write().page_tab = PageTab::Sheet,
                    "Sheet"
                }
                button {
                    r#type: "button",
                    role: "tab",
                    aria_selected: "{page_tab == PageTab::All}",
                    onclick: move |_| state.write().page_tab = PageTab::All,
                    "All sheets"
                }
            }

            if page_tab == PageTab::Sheet {
                div { style: "padding-top:12px",
                    div { class: "page-wrap",
                        {render_page_html(state, pages, geo, si, true)}
                    }
                    p { class: "page-caption", "{summary} · Click an insert to view larger" }
                    dl { class: "kv",
                        div { dt { "Cards" } dd { class: "mono", "{cards_range}" } }
                        div { dt { "Pockets filled" } dd { class: "num", "{filled} of {capacity}" } }
                        div { dt { "Empty pockets" } dd { class: "num", "{empty_count}" } }
                    }
                }
            } else {
                div { class: "all-grid",
                    for idx in 0..total {
                        button {
                            key: "all-{idx}",
                            class: "thumb",
                            r#type: "button",
                            aria_current: if idx == si { "true" } else { "false" },
                            aria_label: "Sheet {idx + 1}",
                            onclick: move |_| {
                                let mut st = state.write();
                                st.page_index = idx;
                                st.page_tab = PageTab::Sheet;
                                st.refresh_previews();
                            },
                            {render_page_html(state, pages, geo, idx, false)}
                            span { class: "small num", "Sheet {idx + 1}" }
                        }
                    }
                }
            }
        }
    }
}

fn render_overlays(mut state: Signal<AppState>, pages: &[Vec<Option<usize>>], _geo: &pdf::Geometry) -> Element {
    let s = state.read();
    let picker_open = s.picker_open;
    let picker_filter = s.picker_filter.clone();
    let picker_era = s.picker_era.clone();
    let selected = s.selected.clone();
    let set_list = s.set_list.clone();
    let dialog = s.dialog.clone();
    let activity_open = s.activity_open;
    let log = s.log.clone();
    let last_export = s.last_export.clone();
    let out_root = s.out_root.clone();
    let preview_uri = s.preview_uri.clone();
    let frame = s.frame();
    let (fw, fh) = frame.size();
    drop(s);

    let fm = platform::file_manager_name();

    rsx! {
        // ---- Set Picker Dialog ----
        if picker_open {
            div {
                class: "layer",
                onclick: move |_| {
                    let mut st = state.write();
                    st.picker_open = false;
                    st.sync_sources();
                },
                div {
                    class: "dialog",
                    role: "dialog",
                    aria_modal: "true",
                    aria_labelledby: "pk-title",
                    onclick: move |e| e.stop_propagation(),
                    div { class: "dialog-head",
                        h2 { id: "pk-title",
                            "Choose sets "
                            span { class: "small muted num", "{selected.len()} selected" }
                        }
                        button {
                            class: "btn icon",
                            r#type: "button",
                            aria_label: "Close",
                            onclick: move |_| {
                                let mut st = state.write();
                                st.picker_open = false;
                                st.sync_sources();
                            },
                            {icon_close()}
                        }
                    }
                    div { class: "dialog-body", style: "padding-bottom:0",
                        div { class: "filter-row",
                            div { class: "ctl",
                                label { class: "visually-hidden", r#for: "pk-filter", "Filter by name or code" }
                                input {
                                    id: "pk-filter",
                                    placeholder: "Filter by name or code",
                                    value: "{picker_filter}",
                                    oninput: move |e| state.write().picker_filter = e.value(),
                                }
                            }
                            button {
                                class: "btn text",
                                r#type: "button",
                                onclick: move |_| state.write().selected.clear(),
                                "Clear selection"
                            }
                        }
                    }
                    div { class: "dialog-body",
                        match &set_list {
                            SetListState::Loading => rsx! {
                                p { class: "muted", "Loading sets from Limitless TCG…" }
                            },
                            SetListState::Failed(err) => rsx! {
                                div { class: "error-box",
                                    span { "Couldn't load the set list: {err}. You can paste a Limitless URL in Sets." }
                                }
                            },
                            SetListState::Ready(sets) => {
                                let f = picker_filter.trim().to_lowercase();
                                let matched: Vec<&SetInfo> = sets
                                    .iter()
                                    .filter(|x| f.is_empty() || x.name.to_lowercase().contains(&f) || x.code.to_lowercase().contains(&f))
                                    .collect();
                                let mut eras: Vec<String> = Vec::new();
                                for x in sets {
                                    if !eras.contains(&x.era) {
                                        eras.push(x.era.clone());
                                    }
                                }
                                let effective_era = if picker_era == "all" || eras.contains(&picker_era) {
                                    picker_era.clone()
                                } else {
                                    "all".to_string()
                                };
                                rsx! {
                                    div { class: "counts scroll", role: "group", aria_label: "Era",
                                        button {
                                            class: "count-card",
                                            r#type: "button",
                                            aria_pressed: "{effective_era == \"all\"}",
                                            onclick: move |_| state.write().picker_era = "all".to_string(),
                                            span { class: "l", "All" }
                                            span { class: "v", "{matched.len()}" }
                                        }
                                        for era in &eras {
                                            {
                                                let era_click = era.clone();
                                                let cnt = matched.iter().filter(|x| &x.era == era).count();
                                                rsx! {
                                                    button {
                                                        key: "era-card-{era}",
                                                        class: "count-card",
                                                        r#type: "button",
                                                        aria_pressed: "{effective_era == *era}",
                                                        onclick: move |_| state.write().picker_era = era_click.clone(),
                                                        span { class: "l", "{era}" }
                                                        span { class: "v", "{cnt}" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    for era in &eras {
                                        if effective_era == "all" || effective_era == *era {
                                            {
                                                let rows: Vec<SetInfo> = matched.iter().filter(|x| &x.era == era).map(|&x| x.clone()).collect();
                                                let codes_all: Vec<String> = rows.iter().map(|r| r.code.clone()).collect();
                                                let codes_none = codes_all.clone();
                                                if rows.is_empty() {
                                                    rsx! {}
                                                } else {
                                                    rsx! {
                                                        div { key: "grp-{era}", class: "pick-group",
                                                            div { class: "group-head",
                                                                span { "{era}" }
                                                                span {
                                                                    button {
                                                                        class: "btn text",
                                                                        r#type: "button",
                                                                        onclick: move |_| {
                                                                            let mut st = state.write();
                                                                            for c in &codes_all {
                                                                                st.selected.insert(c.clone());
                                                                            }
                                                                        },
                                                                        "Select all"
                                                                    }
                                                                    button {
                                                                        class: "btn text",
                                                                        r#type: "button",
                                                                        onclick: move |_| {
                                                                            let mut st = state.write();
                                                                            for c in &codes_none {
                                                                                st.selected.remove(c);
                                                                            }
                                                                        },
                                                                        "Select none"
                                                                    }
                                                                }
                                                            }
                                                            for row in rows {
                                                                {
                                                                    let code = row.code.clone();
                                                                    let code_toggle = row.code.clone();
                                                                    let checked = selected.contains(&code);
                                                                    let date = row.date_label();
                                                                    let meta = if date.is_empty() {
                                                                        format!("{} cards", row.count)
                                                                    } else {
                                                                        format!("{date} · {} cards", row.count)
                                                                    };
                                                                    rsx! {
                                                                        label { key: "pk-{code}", class: "pick-row",
                                                                            input {
                                                                                class: "check",
                                                                                r#type: "checkbox",
                                                                                checked: checked,
                                                                                onchange: move |e| {
                                                                                    let mut st = state.write();
                                                                                    if e.checked() {
                                                                                        st.selected.insert(code_toggle.clone());
                                                                                    } else {
                                                                                        st.selected.remove(&code_toggle);
                                                                                    }
                                                                                },
                                                                            }
                                                                            span { class: "n",
                                                                                "{row.name}"
                                                                                span { class: "mono", "{code}" }
                                                                            }
                                                                            span { class: "d", "{meta}" }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "dialog-foot",
                        button {
                            class: "btn primary",
                            r#type: "button",
                            onclick: move |_| {
                                let mut st = state.write();
                                st.picker_open = false;
                                st.sync_sources();
                            },
                            "Done"
                        }
                    }
                }
            }
        }

        // ---- Export Complete Dialog ----
        if let Some(ActiveDialog::Export) = dialog {
            if let Some(le) = last_export {
                {
                    let many = le.files.len() > 1;
                    let first = le.files.first().cloned();
                    let dir_display = first
                        .as_ref()
                        .and_then(|p| p.parent())
                        .map(|d| d.display().to_string())
                        .unwrap_or_else(|| out_root.display().to_string());
                    rsx! {
                        div {
                            class: "layer",
                            onclick: move |_| state.write().dialog = None,
                            div {
                                class: "dialog sm",
                                role: "dialog",
                                aria_modal: "true",
                                aria_labelledby: "ex-title",
                                onclick: move |e| e.stop_propagation(),
                                div { class: "dialog-head",
                                    h2 { id: "ex-title",
                                        if many { "Your PDFs are ready" } else { "Your PDF is ready" }
                                        span { class: "pill pos", "Ready" }
                                    }
                                    button {
                                        class: "btn icon",
                                        r#type: "button",
                                        aria_label: "Close",
                                        onclick: move |_| state.write().dialog = None,
                                        {icon_close()}
                                    }
                                }
                                div { class: "dialog-body",
                                    for p in &le.files {
                                        {
                                            let name = p.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
                                            let open_p = p.clone();
                                            rsx! {
                                                div { key: "{p.display()}", class: "file-row",
                                                    span { class: "mono", "{name}" }
                                                    if many {
                                                        button {
                                                            class: "btn text sm",
                                                            r#type: "button",
                                                            onclick: move |_| platform::open_path(&open_p),
                                                            "Open"
                                                        }
                                                    } else {
                                                        span { class: "meta num", "{le.pages} pages · {le.sheet}" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    p { class: "small muted", style: "margin-top:8px",
                                        "Saved in "
                                        span { class: "mono", "{dir_display}" }
                                    }
                                }
                                div { class: "dialog-foot",
                                    button {
                                        class: "btn text",
                                        r#type: "button",
                                        onclick: move |_| state.write().dialog = None,
                                        "Close"
                                    }
                                    if let Some(fp) = first {
                                        {
                                            let reveal_p = fp.clone();
                                            let open_p = fp.clone();
                                            rsx! {
                                                button {
                                                    class: "btn",
                                                    r#type: "button",
                                                    onclick: move |_| {
                                                        platform::reveal_path(&reveal_p);
                                                        state.write().dialog = None;
                                                    },
                                                    "Show in {fm}"
                                                }
                                                if !many {
                                                    button {
                                                        class: "btn primary",
                                                        r#type: "button",
                                                        onclick: move |_| {
                                                            platform::open_path(&open_p);
                                                            state.write().dialog = None;
                                                        },
                                                        "Open PDF"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // ---- Enlarge Insert Dialog ----
        if let Some(ActiveDialog::Enlarge(card_idx)) = dialog {
            {
                let s = state.read();
                let card = s.cards.get(card_idx).cloned();
                let uri = if s.preview_index == card_idx {
                    preview_uri.clone()
                } else {
                    card.as_ref().and_then(|c| s.thumbs.get(&c.key()).cloned())
                };
                drop(s);

                if let Some(card) = card {
                    let (sheet_no, pocket_no) = pages
                        .iter()
                        .enumerate()
                        .find_map(|(si, pk)| pk.iter().position(|x| *x == Some(card_idx)).map(|pi| (si + 1, pi + 1)))
                        .unwrap_or((1, 1));
                    rsx! {
                        div {
                            class: "layer",
                            onclick: move |_| state.write().dialog = None,
                            div {
                                class: "dialog sm enlarge",
                                role: "dialog",
                                aria_modal: "true",
                                aria_labelledby: "en-title",
                                onclick: move |e| e.stop_propagation(),
                                div { class: "dialog-head",
                                    h2 { id: "en-title", class: "mono", "{card.label()}" }
                                    button {
                                        class: "btn icon",
                                        r#type: "button",
                                        aria_label: "Close",
                                        onclick: move |_| state.write().dialog = None,
                                        {icon_close()}
                                    }
                                }
                                div { class: "dialog-body",
                                    div { class: "preview-well",
                                        match uri {
                                            Some(u) => rsx! {
                                                div { class: "insert", style: "aspect-ratio: {fw} / {fh};",
                                                    img { class: "insert-img", src: "{u}", alt: "{card.label()}" }
                                                    if frame == Frame::Bleed {
                                                        div { class: "trim bleed-exact" }
                                                    }
                                                }
                                            },
                                            None => rsx! {
                                                div { class: "preview-state", style: "aspect-ratio: {fw} / {fh};",
                                                    p { "Rendering insert…" }
                                                }
                                            },
                                        }
                                    }
                                    p { class: "small muted", style: "margin-top:8px",
                                        if frame == Frame::Bleed {
                                            "Sheet {sheet_no}, pocket {pocket_no} · dashed line = trim"
                                        } else {
                                            "Sheet {sheet_no}, pocket {pocket_no}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else {
                    rsx! {}
                }
            }
        }

        // ---- Activity Drawer ----
        if activity_open {
            aside { class: "activity", aria_label: "Activity",
                div { class: "dialog-head",
                    h2 { "Activity" }
                    button {
                        class: "btn icon",
                        r#type: "button",
                        aria_label: "Close activity",
                        onclick: move |_| state.write().activity_open = false,
                        {icon_close()}
                    }
                }
                ol {
                    for (i, entry) in log.iter().rev().enumerate() {
                        li { key: "act-{i}", class: if entry.err { "act-row err" } else { "act-row" },
                            time { "{entry.time}" }
                            span { "{entry.msg}" }
                        }
                    }
                }
            }
        }
    }
}

fn render_snack(mut state: Signal<AppState>) -> Element {
    let snack = state.read().snack.clone();
    let Some(sn) = snack else {
        return rsx! {};
    };
    let undo = sn.undo_code.clone();
    let retry = sn.retry_load;

    rsx! {
        div { id: "snack", role: "status", aria_live: "polite",
            div { class: "snackbar",
                if sn.err {
                    span { class: "pill neg", "Failed" }
                }
                span { class: "msg", "{sn.msg}" }
                if let Some(code) = undo {
                    button {
                        class: "btn text",
                        r#type: "button",
                        onclick: move |_| {
                            let mut st = state.write();
                            st.selected.insert(code.clone());
                            st.snack = None;
                            st.sync_sources();
                        },
                        "Undo"
                    }
                }
                if retry {
                    button {
                        class: "btn text",
                        r#type: "button",
                        onclick: move |_| {
                            let mut st = state.write();
                            st.snack = None;
                            st.start_load();
                        },
                        "Retry"
                    }
                }
                button {
                    class: "btn icon",
                    r#type: "button",
                    aria_label: "Dismiss",
                    onclick: move |_| state.write().snack = None,
                    {icon_close()}
                }
            }
        }
    }
}
