//! Background work: loading the set list and sets, fetching preview art, and
//! generating the inserts + PDF. Results are reported back to the UI over a
//! channel.

use crate::pdf::{self, Mode};
use crate::render::{on_white, render, Frame, RenderSettings, Style};
use crate::scrape::{self, Card, CardSet, SetInfo};
use image::codecs::jpeg::JpegEncoder;
use image::DynamicImage;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

/// Card art keyed by `Card::key()`.
pub type ImageCache = Arc<Mutex<HashMap<String, Arc<DynamicImage>>>>;

pub enum Msg {
    SetList(Result<Vec<SetInfo>, String>),
    SetsLoaded(Result<Vec<CardSet>, String>),
    PreviewArt(String, Result<Arc<DynamicImage>, String>),
    Progress { done: usize, total: usize },
    Log(String),
    /// The PDFs written (one, or several for a print package).
    Finished(Result<Vec<PathBuf>, String>),
}

#[derive(Clone)]
pub struct Notifier {
    tx: Sender<Msg>,
    ctx: eframe::egui::Context,
}

impl Notifier {
    pub fn new(tx: Sender<Msg>, ctx: eframe::egui::Context) -> Self {
        Self { tx, ctx }
    }
    pub fn send(&self, msg: Msg) {
        let _ = self.tx.send(msg);
        self.ctx.request_repaint();
    }
}

pub fn load_set_list(n: Notifier) {
    std::thread::spawn(move || {
        let res = scrape::client().and_then(|c| scrape::fetch_set_list(&c));
        n.send(Msg::SetList(res.map_err(|e| format!("{e:#}"))));
    });
}

/// Loads several sets/URLs in parallel. `info` maps set codes to
/// (release date, full name) from the set list, so cards can be ordered by
/// set age and labelled with their set name.
pub fn load_sets(urls: Vec<String>, info: HashMap<String, (u32, String)>, n: Notifier) {
    std::thread::spawn(move || {
        let client = match scrape::client() {
            Ok(c) => c,
            Err(e) => return n.send(Msg::SetsLoaded(Err(format!("{e:#}")))),
        };
        let next = AtomicUsize::new(0);
        let results: Mutex<Vec<Option<Result<CardSet, String>>>> = Mutex::new((0..urls.len()).map(|_| None).collect());
        std::thread::scope(|scope| {
            for _ in 0..4.min(urls.len()) {
                scope.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    if i >= urls.len() {
                        break;
                    }
                    let res = scrape::fetch_set(&client, &urls[i]).map_err(|e| format!("{}: {e:#}", urls[i]));
                    results.lock().unwrap()[i] = Some(res);
                });
            }
        });
        let mut sets = Vec::new();
        let mut errors = Vec::new();
        for r in results.into_inner().unwrap().into_iter().flatten() {
            match r {
                Ok(mut set) => {
                    for c in &mut set.cards {
                        if let Some((release, name)) = info.get(&c.set_code) {
                            c.release = *release;
                            if c.set_name == c.set_code {
                                c.set_name = name.clone();
                            }
                        }
                    }
                    sets.push(set);
                }
                Err(e) => errors.push(e),
            }
        }
        if sets.is_empty() {
            n.send(Msg::SetsLoaded(Err(errors.join("\n"))));
        } else {
            for e in errors {
                n.send(Msg::Log(format!("Skipped {e}")));
            }
            n.send(Msg::SetsLoaded(Ok(sets)));
        }
    });
}

pub fn load_preview_art(card: &Card, cache: ImageCache, n: Notifier) {
    let card = card.clone();
    std::thread::spawn(move || {
        let res = scrape::client()
            .and_then(|c| scrape::download_image(&c, &card))
            .map(Arc::new)
            .map_err(|e| format!("{e:#}"));
        if let Ok(img) = &res {
            cache.lock().unwrap().insert(card.key(), img.clone());
        }
        n.send(Msg::PreviewArt(card.key(), res));
    });
}

pub struct Job {
    /// Cards in print order (already sorted).
    pub cards: Vec<Card>,
    /// Short name for the output folder and file, e.g. "DLR" or "DLR+PFL".
    pub name: String,
    /// Human-readable title for the PDF and slug.
    pub title: String,
    pub settings: RenderSettings,
    pub options: pdf::Options,
    pub save_pngs: bool,
    pub out_root: PathBuf,
}

impl Job {
    pub fn out_dir(&self) -> PathBuf {
        self.out_root.join(&self.name)
    }

    pub fn frame(&self) -> Frame {
        if self.options.print_shop() {
            Frame::Bleed
        } else {
            Frame::Rounded
        }
    }

    pub fn pdf_name(&self, o: &pdf::Options) -> String {
        let style = match self.settings.style {
            Style::Art => "",
            Style::PrinterFriendly => "_printer-friendly",
        };
        let mode = match o.mode {
            Mode::Home if o.duplex() => "_double-sided".to_string(),
            Mode::Home => String::new(),
            Mode::Sheets => {
                let paper = pdf::PAPERS[o.paper].name.split(" (").next().unwrap_or("sheet");
                let gutter = if o.no_gutter { "_no-gutter" } else { "" };
                format!("_print-ready_{}{gutter}", paper.replace(" × ", "x").replace(' ', ""))
            }
            Mode::PerCard | Mode::Package => "_print-ready_per-card".to_string(),
        };
        let stack = if o.stacked() { "_cut-stack" } else { "" };
        format!("{}_inserts{style}{mode}{stack}.pdf", self.name)
    }
}

pub fn generate(job: Job, cache: ImageCache, n: Notifier) {
    std::thread::spawn(move || {
        let res = run(&job, &cache, &n).map_err(|e| format!("{e:#}"));
        n.send(Msg::Finished(res));
    });
}

/// Today's date as yyyy-mm-dd (UTC), without pulling in a date crate.
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    // Howard Hinnant's civil_from_days.
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

fn run(job: &Job, cache: &ImageCache, n: &Notifier) -> anyhow::Result<Vec<PathBuf>> {
    let total = job.cards.len();
    let out_dir = job.out_dir();
    let png_dir = out_dir.join("inserts");
    std::fs::create_dir_all(&out_dir)?;
    if job.save_pngs {
        std::fs::create_dir_all(&png_dir)?;
    }

    let frame = job.frame();
    let needs_art = job.settings.style == Style::Art;
    let client = scrape::client()?;
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let jpegs: Mutex<Vec<Option<Vec<u8>>>> = Mutex::new(vec![None; total]);

    n.send(Msg::Log(format!("Generating {total} inserts for {}…", job.title)));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= total {
                    break;
                }
                let card = &job.cards[i];
                let label = card.label();

                let art = if needs_art {
                    let cached = cache.lock().unwrap().get(&card.key()).cloned();
                    match cached {
                        Some(a) => Some(a),
                        None => match scrape::download_image(&client, card) {
                            Ok(img) => {
                                let img = Arc::new(img);
                                cache.lock().unwrap().insert(card.key(), img.clone());
                                Some(img)
                            }
                            Err(e) => {
                                n.send(Msg::Log(format!("Skipped {label}: {e:#}")));
                                None
                            }
                        },
                    }
                } else {
                    None
                };

                if !needs_art || art.is_some() {
                    let insert = render(card, art.as_deref(), &job.settings, frame, 1.0, false);
                    if job.save_pngs {
                        let file = format!("{}_{}.png", card.set_code, card.display_number());
                        let path = png_dir.join(file);
                        if let Err(e) = insert.save(&path) {
                            n.send(Msg::Log(format!("Could not save {}: {e}", path.display())));
                        }
                    }
                    let mut buf = Vec::new();
                    let quality = if frame == Frame::Bleed { 95 } else { 92 };
                    match JpegEncoder::new_with_quality(&mut buf, quality).encode_image(&on_white(&insert)) {
                        Ok(()) => jpegs.lock().unwrap()[i] = Some(buf),
                        Err(e) => n.send(Msg::Log(format!("Could not encode {label}: {e}"))),
                    }
                }
                let d = done.fetch_add(1, Ordering::SeqCst) + 1;
                n.send(Msg::Progress { done: d, total });
            });
        }
    });

    let jpegs = jpegs.into_inner().unwrap();
    let ok = jpegs.iter().filter(|j| j.is_some()).count();
    if ok == 0 {
        anyhow::bail!("No inserts could be created.");
    }
    let (img_w, img_h) = frame.size();
    let date = today();
    let mut written = Vec::new();
    for o in job.options.variants() {
        n.send(Msg::Log(format!("Building {}…", job.pdf_name(&o))));
        let geo = pdf::geometry(&o);
        let slug = |page: usize, pages: usize| {
            let stack = if o.stacked() { " · cut & stack order" } else { "" };
            let gutter = if o.no_gutter { "shared cuts" } else { "double-cut gutters" };
            format!(
                "{} · sheet {} of {} · {}-up, {gutter} · trim 2.5 × 3.5 in, bleed 0.125 in · print at 100%{stack} · {date}",
                job.title,
                page + 1,
                pages,
                geo.per_page(),
            )
        };
        let bytes = pdf::build(&pdf::Document {
            jpegs: &jpegs,
            img_w,
            img_h,
            options: o,
            title: format!("{} inserts", job.title),
            slug: &slug,
        });
        let pdf_path = out_dir.join(job.pdf_name(&o));
        std::fs::write(&pdf_path, bytes)?;

        let pages = pdf::layout(total, geo.per_page(), o.duplex(), o.stacked()).len();
        let summary = match o.mode {
            Mode::Home if o.duplex() => {
                format!("{pages} pages ({} sheets, print double-sided, flip on long edge)", pages / 2)
            }
            Mode::Home => format!("{pages} pages"),
            Mode::Sheets | Mode::Package => {
                let gutter = if o.no_gutter { "no gutter" } else { "with gutters" };
                format!("{pages} sheets on {}, {}-up, {gutter}", pdf::PAPERS[o.paper].name, geo.per_page())
            }
            Mode::PerCard => format!("{pages} pages, one card each, with 1/8\" bleed"),
        };
        n.send(Msg::Log(format!("  {summary}")));
        written.push(pdf_path);
    }
    n.send(Msg::Log(format!("Done: {ok}/{total} inserts, {} PDF{}.", written.len(), if written.len() == 1 { "" } else { "s" })));
    if job.options.stacked() {
        n.send(Msg::Log(
            "Cut & stack: keep sheets in order, cut the whole stack, then stack the piles \
             left-to-right, top-to-bottom (first pile on top)."
                .into(),
        ));
    }
    if job.save_pngs {
        n.send(Msg::Log(format!("PNG images saved in {}", png_dir.display())));
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sort::{sort_cards, SortOptions};

    /// Network test: `INSERTS_OUT=/some/dir cargo test --release -- --ignored`
    #[test]
    #[ignore]
    fn generates_all_modes() {
        let out_root = PathBuf::from(std::env::var("INSERTS_OUT").expect("set INSERTS_OUT"));
        let client = scrape::client().unwrap();
        let list = scrape::fetch_set_list(&client).unwrap();
        assert!(list.iter().any(|s| s.code == "DLR"));
        let release: HashMap<String, u32> = list.iter().map(|s| (s.code.clone(), s.release)).collect();
        let mut cards = Vec::new();
        for code in ["MEE", "DLR"] {
            let mut set = scrape::fetch_set(&client, &format!("{}/cards/{code}", scrape::BASE)).unwrap();
            for c in &mut set.cards {
                c.release = release[&c.set_code];
            }
            cards.extend(set.cards);
        }
        sort_cards(&mut cards, SortOptions::default());
        assert_eq!(cards[0].set_code, "MEE");
        let cache = ImageCache::default();
        let (tx, rx) = std::sync::mpsc::channel();
        let n = Notifier::new(tx, eframe::egui::Context::default());
        let modes = [
            pdf::Options { mode: Mode::Home, ..Default::default() },
            pdf::Options { mode: Mode::Home, double_sided: true, ..Default::default() },
            pdf::Options { mode: Mode::Home, cut_stack: true, ..Default::default() },
            pdf::Options { mode: Mode::Sheets, cut_stack: true, both_gutters: true, ..Default::default() },
            pdf::Options { mode: Mode::PerCard, ..Default::default() },
            pdf::Options { mode: Mode::Package, ..Default::default() },
        ];
        for style in [Style::Art, Style::PrinterFriendly] {
            for options in modes {
                let job = Job {
                    cards: cards.clone(),
                    name: "MEE+DLR".into(),
                    title: "Mega Evolution Energy + Delta Reign".into(),
                    settings: RenderSettings {
                        style,
                        show_name: true,
                        show_set: true,
                        set_label: crate::render::SetLabel::Both,
                        ..Default::default()
                    },
                    options,
                    save_pngs: false,
                    out_root: out_root.clone(),
                };
                let pdfs = run(&job, &cache, &n).unwrap();
                assert_eq!(pdfs.len(), options.variants().len());
                assert!(pdfs.iter().all(|p| p.exists()));
            }
        }
        for m in rx.try_iter() {
            if let Msg::Log(l) = m {
                println!("{l}");
            }
        }
    }
}
