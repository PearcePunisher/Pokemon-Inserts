//! Page geometry, card ordering and PDF output.
//!
//! Three output modes:
//! - **Home**: US Letter, 3x3 rounded inserts for a home printer. Optional
//!   double-sided binder mode: each printed sheet becomes one 9-pocket binder
//!   page, front = cards 1-9, back = cards 10-18. Print duplex with "flip on
//!   long edge". Flipping the paper and flipping the binder page both mirror
//!   left/right, so the two mirrors cancel and the back page uses the same
//!   natural left-to-right order as the front.
//! - **Sheets**: print-shop imposition. Square-cut cards with 1/8" bleed on a
//!   larger sheet, with crop marks, registration targets, CMYK color bars and
//!   a slug line in the margins.
//! - **PerCard**: one card per page at trim + bleed, with TrimBox/BleedBox set
//!   (what online card printers usually ask for). Optional crop marks.
//!
//! All geometry is in PDF points (1/72"), measured from the top-left corner.

use crate::text::{fonts, Line};
use image::{Rgba, RgbaImage};
use pdf_writer::types::{OutputIntentSubtype, TrappingStatus};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, TextStr};

pub const TRIM_W: f32 = 180.0; // 2.5in
pub const TRIM_H: f32 = 252.0; // 3.5in
/// Standard 1/8" bleed.
pub const BLEED: f32 = 9.0;
const GAP: f32 = 2.88; // 0.04in between home-printed inserts
/// Corner radius of a home insert in points (matches render's 40px at 300 DPI).
pub const CORNER_RADIUS: f32 = 9.6;

/// Crop marks start this far outside the bleed so they never print on a card.
const MARK_OFFSET: f32 = 3.0;
const MARK_LEN: f32 = 18.0;
pub const MARK_WIDTH: f32 = 0.25;
/// Margin reserved around an imposed sheet for marks.
const SHEET_MARGIN: f32 = 36.0;
const SHEET_BOTTOM: f32 = 54.0;
const PATCH_W: f32 = 12.0;
const PATCH_H: f32 = 10.0;
pub const SLUG_H: f32 = 7.0;
/// Resolution of the rasterised slug text.
const SLUG_DPI: f32 = 600.0;

static SRGB_ICC: &[u8] = include_bytes!("../assets/sRGB-v4.icc");

pub type Rect4 = [f32; 4];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    Home,
    Sheets,
    PerCard,
    /// Sheets with and without gutters, plus one card per page (three PDFs).
    /// Previews as Sheets.
    Package,
}

pub struct Paper {
    pub name: &'static str,
    pub w: f32,
    pub h: f32,
}

const MM: f32 = 72.0 / 25.4;
pub const PAPERS: [Paper; 8] = [
    Paper { name: "Letter (8.5 × 11 in)", w: 612.0, h: 792.0 },
    Paper { name: "Legal (8.5 × 14 in)", w: 612.0, h: 1008.0 },
    Paper { name: "Tabloid (11 × 17 in)", w: 792.0, h: 1224.0 },
    Paper { name: "12 × 18 in", w: 864.0, h: 1296.0 },
    Paper { name: "13 × 19 in", w: 936.0, h: 1368.0 },
    Paper { name: "A4 (210 × 297 mm)", w: 210.0 * MM, h: 297.0 * MM },
    Paper { name: "A3 (297 × 420 mm)", w: 297.0 * MM, h: 420.0 * MM },
    Paper { name: "SRA3 (320 × 450 mm)", w: 320.0 * MM, h: 450.0 * MM },
];
/// Default press sheet: 12 x 18 in.
pub const DEFAULT_PAPER: usize = 3;

/// Which gaps between home inserts to remove. With a gap removed,
/// neighbouring inserts share an edge so a single cut separates them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Spacing {
    /// Columns touch (no space between side-by-side inserts).
    pub no_h_gap: bool,
    /// Rows touch (no space between stacked inserts).
    pub no_v_gap: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Marks {
    pub crop: bool,
    pub registration: bool,
    pub color_bars: bool,
    pub slug: bool,
}

impl Default for Marks {
    fn default() -> Self {
        Self { crop: true, registration: true, color_bars: true, slug: true }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Options {
    pub mode: Mode,
    /// Home mode: double-sided binder pages.
    pub double_sided: bool,
    /// Home mode: gaps between inserts.
    pub spacing: Spacing,
    /// Home (single-sided) and Sheets: order for cutting a whole stack at once.
    pub cut_stack: bool,
    /// Sheets: index into `PAPERS`.
    pub paper: usize,
    /// Sheets: cards share trim lines (one cut between neighbours) instead of
    /// each card keeping its own bleed in a double-cut gutter.
    pub no_gutter: bool,
    /// Sheets: also export the version with the other gutter setting.
    pub both_gutters: bool,
    /// Sheets: all marks. PerCard: crop marks only.
    pub marks: Marks,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            mode: Mode::Home,
            double_sided: false,
            spacing: Spacing::default(),
            cut_stack: false,
            paper: DEFAULT_PAPER,
            no_gutter: false,
            both_gutters: false,
            marks: Marks::default(),
        }
    }
}

impl Options {
    pub fn print_shop(&self) -> bool {
        self.mode != Mode::Home
    }
    pub fn rounded(&self) -> bool {
        !self.print_shop()
    }
    pub fn duplex(&self) -> bool {
        self.mode == Mode::Home && self.double_sided
    }
    pub fn stacked(&self) -> bool {
        self.cut_stack && !self.duplex() && self.mode != Mode::PerCard
    }

    /// The PDFs one export produces.
    pub fn variants(&self) -> Vec<Options> {
        let with = |mode: Mode, no_gutter: bool| Options { mode, no_gutter, both_gutters: false, ..*self };
        match self.mode {
            Mode::Home | Mode::PerCard => vec![*self],
            Mode::Sheets if self.both_gutters => {
                vec![with(Mode::Sheets, self.no_gutter), with(Mode::Sheets, !self.no_gutter)]
            }
            Mode::Sheets => vec![*self],
            Mode::Package => vec![with(Mode::Sheets, false), with(Mode::Sheets, true), with(Mode::PerCard, false)],
        }
    }
}

/// Where one card goes on a page.
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    /// The placed image, including bleed.
    pub image: Rect4,
    /// The finished card edge.
    pub trim: Rect4,
    /// The part of `image` that is drawn. Equals `image` except on
    /// gutterless sheets, where bleed only shows on the outside of the grid.
    pub clip: Rect4,
}

#[derive(Clone, Copy, Debug)]
pub enum Mark {
    /// Crop mark, drawn in registration color.
    Line { from: (f32, f32), to: (f32, f32) },
    /// Registration target (circle + crosshair), in registration color.
    Target { cx: f32, cy: f32, r: f32 },
    /// Color bar patch in CMYK.
    Patch { rect: Rect4, cmyk: [f32; 4] },
}

#[derive(Clone, Debug)]
pub struct Geometry {
    pub page_w: f32,
    pub page_h: f32,
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<Cell>,
    pub marks: Vec<Mark>,
    /// Top-left of the slug text band (height `SLUG_H`), when enabled.
    pub slug: Option<(f32, f32)>,
    /// PerCard pages: (trim box, bleed box).
    pub boxes: Option<(Rect4, Rect4)>,
}

impl Geometry {
    pub fn per_page(&self) -> usize {
        self.cells.len()
    }
}

fn inset(r: Rect4, d: f32) -> Rect4 {
    [r[0] + d, r[1] + d, r[2] - 2.0 * d, r[3] - 2.0 * d]
}

/// Crop marks outside `outer` (the bleed edge of the grid) for each trim
/// line in `xs` (vertical marks) and `ys` (horizontal marks).
fn crop_marks(outer: Rect4, xs: &[f32], ys: &[f32]) -> Vec<Mark> {
    let [l, t, w, h] = outer;
    let (r, b) = (l + w, t + h);
    let (o, len) = (MARK_OFFSET, MARK_LEN);
    let mut marks = Vec::new();
    for &x in xs {
        marks.push(Mark::Line { from: (x, t - o), to: (x, t - o - len) });
        marks.push(Mark::Line { from: (x, b + o), to: (x, b + o + len) });
    }
    for &y in ys {
        marks.push(Mark::Line { from: (l - o, y), to: (l - o - len, y) });
        marks.push(Mark::Line { from: (r + o, y), to: (r + o + len, y) });
    }
    marks
}

/// Home layout: 3x3 cells centred on Letter, so front and back line up
/// when printed duplex.
pub fn home_cells(spacing: Spacing) -> Vec<Cell> {
    const COLS: usize = 3;
    let gx = if spacing.no_h_gap { 0.0 } else { GAP };
    let gy = if spacing.no_v_gap { 0.0 } else { GAP };
    let grid_w = 3.0 * TRIM_W + 2.0 * gx;
    let grid_h = 3.0 * TRIM_H + 2.0 * gy;
    let left = (612.0 - grid_w) / 2.0;
    let top = (792.0 - grid_h) / 2.0;
    (0..9)
        .map(|cell| {
            let (r, c) = (cell / COLS, cell % COLS);
            let rect = [left + c as f32 * (TRIM_W + gx), top + r as f32 * (TRIM_H + gy), TRIM_W, TRIM_H];
            Cell { image: rect, trim: rect, clip: rect }
        })
        .collect()
}

/// Distance between neighbouring cards' trim edges.
fn pitch(no_gutter: bool) -> (f32, f32) {
    if no_gutter {
        (TRIM_W, TRIM_H)
    } else {
        (TRIM_W + 2.0 * BLEED, TRIM_H + 2.0 * BLEED)
    }
}

/// How many bled cards fit on a page of `w` x `h` with room for marks.
fn sheet_fit(w: f32, h: f32, no_gutter: bool) -> (usize, usize) {
    let (pw, ph) = pitch(no_gutter);
    // The grid is n pitches plus whatever bleed sticks out past the pitch.
    let (ew, eh) = (TRIM_W + 2.0 * BLEED - pw, TRIM_H + 2.0 * BLEED - ph);
    let cols = ((w - 2.0 * SHEET_MARGIN - ew) / pw).floor().max(0.0) as usize;
    let rows = ((h - SHEET_MARGIN - SHEET_BOTTOM - eh) / ph).floor().max(0.0) as usize;
    (cols, rows)
}

pub fn geometry(o: &Options) -> Geometry {
    match o.mode {
        Mode::Home => Geometry {
            page_w: 612.0,
            page_h: 792.0,
            cols: 3,
            rows: 3,
            cells: home_cells(o.spacing),
            marks: Vec::new(),
            slug: None,
            boxes: None,
        },
        Mode::Sheets | Mode::Package => sheet_geometry(&PAPERS[o.paper.min(PAPERS.len() - 1)], o.marks, o.no_gutter),
        Mode::PerCard => {
            let margin = if o.marks.crop { MARK_OFFSET + MARK_LEN + 6.0 } else { 0.0 };
            let image = [margin, margin, TRIM_W + 2.0 * BLEED, TRIM_H + 2.0 * BLEED];
            let trim = inset(image, BLEED);
            let marks = if o.marks.crop {
                crop_marks(image, &[trim[0], trim[0] + TRIM_W], &[trim[1], trim[1] + TRIM_H])
            } else {
                Vec::new()
            };
            Geometry {
                page_w: image[2] + 2.0 * margin,
                page_h: image[3] + 2.0 * margin,
                cols: 1,
                rows: 1,
                cells: vec![Cell { image, trim, clip: image }],
                marks,
                slug: None,
                boxes: Some((trim, image)),
            }
        }
    }
}

fn sheet_geometry(paper: &Paper, m: Marks, no_gutter: bool) -> Geometry {
    // Use whichever orientation fits more cards (portrait on a tie).
    let (pc, pr) = sheet_fit(paper.w, paper.h, no_gutter);
    let (lc, lr) = sheet_fit(paper.h, paper.w, no_gutter);
    let (w, h, cols, rows) =
        if lc * lr > pc * pr { (paper.h, paper.w, lc, lr) } else { (paper.w, paper.h, pc, pr) };
    let (pw, ph) = pitch(no_gutter);
    let (cw, ch) = (TRIM_W + 2.0 * BLEED, TRIM_H + 2.0 * BLEED);
    // Outer bleed edge of the whole grid.
    let (grid_w, grid_h) = ((cols - 1) as f32 * pw + cw, (rows - 1) as f32 * ph + ch);
    let left = (w - grid_w) / 2.0;
    let top = SHEET_MARGIN + (h - SHEET_MARGIN - SHEET_BOTTOM - grid_h) / 2.0;
    let bottom = top + grid_h;

    // With gutters, cards abut bleed-to-bleed: each gutter is two bleeds wide
    // and gets cut twice, so every card keeps its full bleed. Without, cards
    // share trim lines and each image is clipped to its own trim except on
    // the outside of the grid.
    let cells: Vec<Cell> = (0..rows * cols)
        .map(|i| {
            let (r, c) = (i / cols, i % cols);
            let image = [left + c as f32 * pw, top + r as f32 * ph, cw, ch];
            let trim = inset(image, BLEED);
            let clip = if no_gutter {
                let x0 = if c == 0 { image[0] } else { trim[0] };
                let y0 = if r == 0 { image[1] } else { trim[1] };
                let x1 = if c == cols - 1 { image[0] + cw } else { trim[0] + TRIM_W };
                let y1 = if r == rows - 1 { image[1] + ch } else { trim[1] + TRIM_H };
                [x0, y0, x1 - x0, y1 - y0]
            } else {
                image
            };
            Cell { image, trim, clip }
        })
        .collect();

    let mut marks = Vec::new();
    if m.crop {
        let mut xs: Vec<f32> = (0..cols)
            .flat_map(|c| {
                let x = left + c as f32 * pw + BLEED;
                [x, x + TRIM_W]
            })
            .collect();
        let mut ys: Vec<f32> = (0..rows)
            .flat_map(|r| {
                let y = top + r as f32 * ph + BLEED;
                [y, y + TRIM_H]
            })
            .collect();
        // Shared trim lines (no gutter) get one mark, not two.
        xs.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        ys.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        marks.extend(crop_marks([left, top, grid_w, grid_h], &xs, &ys));
    }
    if m.registration {
        // Diagonally outside each grid corner, clear of the crop marks.
        let d = MARK_OFFSET + MARK_LEN / 2.0 + 3.0;
        for (cx, cy) in [(left - d, top - d), (left + grid_w + d, top - d), (left - d, bottom + d), (left + grid_w + d, bottom + d)] {
            marks.push(Mark::Target { cx, cy, r: 6.0 });
        }
    }
    let mut band_y = bottom + MARK_OFFSET + MARK_LEN + 4.0;
    if m.color_bars {
        let patches: [[f32; 4]; 15] = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            [0.0, 1.0, 1.0, 0.0],
            [1.0, 0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0, 0.0],
            [1.0, 1.0, 1.0, 0.0],
            [0.5, 0.0, 0.0, 0.0],
            [0.0, 0.5, 0.0, 0.0],
            [0.0, 0.0, 0.5, 0.0],
            [0.0, 0.0, 0.0, 0.75],
            [0.0, 0.0, 0.0, 0.5],
            [0.0, 0.0, 0.0, 0.25],
            [0.0, 0.0, 0.0, 0.1],
        ];
        let x0 = (w - patches.len() as f32 * PATCH_W) / 2.0;
        for (i, cmyk) in patches.into_iter().enumerate() {
            marks.push(Mark::Patch { rect: [x0 + i as f32 * PATCH_W, band_y, PATCH_W, PATCH_H], cmyk });
        }
        band_y += PATCH_H + 4.0;
    }
    let slug = m.slug.then_some((left, band_y));
    Geometry { page_w: w, page_h: h, cols, rows, cells, marks, slug, boxes: None }
}

/// For each page, the card index (if any) in each cell.
///
/// - `duplex`: pages come in front/back pairs, each sheet holding 2 * per_page
///   consecutive cards.
/// - `stacked` (cut & stack): slot `s` on page `p` gets card `s * pages + p`,
///   so after printing, stacking the sheets, cutting the stack and putting the
///   piles on top of each other in reading order, the cards are in order.
pub fn layout(card_count: usize, per_page: usize, duplex: bool, stacked: bool) -> Vec<Vec<Option<usize>>> {
    let per_page = per_page.max(1);
    let seq = |start: usize| -> Vec<Option<usize>> {
        (0..per_page).map(|i| Some(start + i).filter(|&c| c < card_count)).collect()
    };
    if duplex {
        let sheets = card_count.div_ceil(per_page * 2);
        return (0..sheets)
            .flat_map(|s| [seq(s * per_page * 2), seq(s * per_page * 2 + per_page)])
            .collect();
    }
    let pages = card_count.div_ceil(per_page);
    if stacked {
        return (0..pages)
            .map(|p| (0..per_page).map(|s| Some(s * pages + p).filter(|&c| c < card_count)).collect())
            .collect();
    }
    (0..pages).map(|p| seq(p * per_page)).collect()
}

/// Rasterises a line of slug text into a 1-bit image mask (0 = ink).
fn slug_mask(text: &str) -> (u32, u32, Vec<u8>) {
    let px_per_pt = SLUG_DPI / 72.0;
    let h = (SLUG_H * px_per_pt).round() as u32;
    let line = Line::new(text, &[&fonts().sans], SLUG_H * 0.8 * px_per_pt);
    let w = (line.width() + 8.0).ceil() as u32;
    let mut img = RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255]));
    line.draw_centered(&mut img, w as f32 / 2.0, h as f32 / 2.0, [0, 0, 0], None);
    let row_bytes = w.div_ceil(8) as usize;
    let mut bits = vec![0xFFu8; row_bytes * h as usize];
    for (x, y, p) in img.enumerate_pixels() {
        if p[0] < 128 {
            bits[y as usize * row_bytes + x as usize / 8] &= !(0x80 >> (x % 8));
        }
    }
    (w, h, bits)
}

/// Draws a circle as four Bézier arcs.
fn circle(c: &mut Content, cx: f32, cy: f32, r: f32) {
    const K: f32 = 0.552_284_8;
    let k = K * r;
    c.move_to(cx + r, cy);
    c.cubic_to(cx + r, cy + k, cx + k, cy + r, cx, cy + r);
    c.cubic_to(cx - k, cy + r, cx - r, cy + k, cx - r, cy);
    c.cubic_to(cx - r, cy - k, cx - k, cy - r, cx, cy - r);
    c.cubic_to(cx + k, cy - r, cx + r, cy - k, cx + r, cy);
    c.close_path();
}

pub struct Document<'a> {
    /// `jpegs[i]` is the encoded insert for card `i` (or `None` if it failed;
    /// its cell is left blank so positions stay correct).
    pub jpegs: &'a [Option<Vec<u8>>],
    pub img_w: u32,
    pub img_h: u32,
    pub options: Options,
    pub title: String,
    /// Slug text for page `i` of `n` (Sheets mode with slug enabled).
    pub slug: &'a dyn Fn(usize, usize) -> String,
}

pub fn build(doc: &Document) -> Vec<u8> {
    let o = doc.options;
    let geo = geometry(&o);
    let pages = layout(doc.jpegs.len(), geo.per_page(), o.duplex(), o.stacked());

    let mut pdf = Pdf::new();
    let mut alloc = Ref::new(1);
    let catalog_id = alloc.bump();
    let tree_id = alloc.bump();
    let info_id = alloc.bump();
    let icc_id = alloc.bump();

    pdf.icc_profile(icc_id, SRGB_ICC).n(3).alternate().srgb();

    let image_ids: Vec<Option<Ref>> = doc
        .jpegs
        .iter()
        .map(|j| {
            j.as_ref().map(|data| {
                let id = alloc.bump();
                let mut x = pdf.image_xobject(id, data);
                x.filter(Filter::DctDecode);
                x.width(doc.img_w as i32);
                x.height(doc.img_h as i32);
                x.color_space().icc_based(icc_id);
                x.bits_per_component(8);
                id
            })
        })
        .collect();

    let ph = geo.page_h;
    let total_pages = pages.len();
    let mut page_ids = Vec::new();
    for (page_no, cells) in pages.iter().enumerate() {
        let page_id = alloc.bump();
        let content_id = alloc.bump();
        page_ids.push(page_id);

        let mut content = Content::new();
        let mut names = Vec::new();
        for (cell, card) in cells.iter().enumerate() {
            let Some(id) = card.and_then(|c| image_ids[c]) else { continue };
            let [x, top, w, h] = geo.cells[cell].image;
            let [cx, cy, cw, ch] = geo.cells[cell].clip;
            let name = format!("Im{cell}");
            content.save_state();
            if geo.cells[cell].clip != geo.cells[cell].image {
                content.rect(cx, ph - cy - ch, cw, ch);
                content.clip_nonzero();
                content.end_path();
            }
            content.transform([w, 0.0, 0.0, h, x, ph - top - h]);
            content.x_object(Name(name.as_bytes()));
            content.restore_state();
            names.push((name, id));
        }

        // Marks: crop + registration in the "All" separation (every plate),
        // color bars in CMYK.
        let uses_all = geo.marks.iter().any(|m| !matches!(m, Mark::Patch { .. }));
        if uses_all {
            content.save_state();
            content.set_stroke_color_space(pdf_writer::types::ColorSpaceOperand::Named(Name(b"All")));
            content.set_stroke_color([1.0]);
            content.set_line_width(MARK_WIDTH);
            for m in &geo.marks {
                match *m {
                    Mark::Line { from, to } => {
                        content.move_to(from.0, ph - from.1);
                        content.line_to(to.0, ph - to.1);
                        content.stroke();
                    }
                    Mark::Target { cx, cy, r } => {
                        let cy = ph - cy;
                        circle(&mut content, cx, cy, r);
                        circle(&mut content, cx, cy, r * 0.5);
                        content.move_to(cx - r * 1.5, cy);
                        content.line_to(cx + r * 1.5, cy);
                        content.move_to(cx, cy - r * 1.5);
                        content.line_to(cx, cy + r * 1.5);
                        content.stroke();
                    }
                    Mark::Patch { .. } => {}
                }
            }
            content.restore_state();
        }
        for m in &geo.marks {
            if let Mark::Patch { rect: [x, y, w, h], cmyk: [c, m, yy, k] } = *m {
                content.set_fill_cmyk(c, m, yy, k);
                content.rect(x, ph - y - h, w, h);
                content.fill_nonzero();
            }
        }

        let mut slug_id = None;
        if let Some((sx, sy)) = geo.slug {
            let (w, h, bits) = slug_mask(&(doc.slug)(page_no, total_pages));
            let id = alloc.bump();
            let packed = miniz_oxide::deflate::compress_to_vec_zlib(&bits, 6);
            let mut x = pdf.image_xobject(id, &packed);
            x.filter(Filter::FlateDecode);
            x.width(w as i32);
            x.height(h as i32);
            x.image_mask(true);
            x.finish();
            let scale = 72.0 / SLUG_DPI;
            let (wpt, hpt) = (w as f32 * scale, h as f32 * scale);
            content.save_state();
            content.set_fill_cmyk(0.0, 0.0, 0.0, 1.0);
            content.transform([wpt, 0.0, 0.0, hpt, sx, ph - sy - hpt]);
            content.x_object(Name(b"Slug"));
            content.restore_state();
            slug_id = Some(id);
        }
        pdf.stream(content_id, &content.finish());

        let mut page = pdf.page(page_id);
        page.media_box(Rect::new(0.0, 0.0, geo.page_w, ph));
        if let Some((trim, bleed)) = geo.boxes {
            let to_pdf = |[x, y, w, h]: Rect4| Rect::new(x, ph - y - h, x + w, ph - y);
            page.trim_box(to_pdf(trim));
            page.bleed_box(to_pdf(bleed));
        }
        page.parent(tree_id);
        page.contents(content_id);
        let mut resources = page.resources();
        if uses_all {
            let mut spaces = resources.color_spaces();
            let mut sep = spaces.insert(Name(b"All")).start::<pdf_writer::writers::ColorSpace>().separation(Name(b"All"));
            sep.alternate_color_space().device_cmyk();
            sep.tint_exponential()
                .domain([0.0, 1.0])
                .c0([0.0, 0.0, 0.0, 0.0])
                .c1([1.0, 1.0, 1.0, 1.0])
                .n(1.0);
            sep.finish();
            spaces.finish();
        }
        let mut xobjects = resources.x_objects();
        for (name, id) in &names {
            xobjects.pair(Name(name.as_bytes()), *id);
        }
        if let Some(id) = slug_id {
            xobjects.pair(Name(b"Slug"), id);
        }
        xobjects.finish();
        resources.finish();
        page.finish();
    }

    pdf.pages(tree_id).kids(page_ids.iter().copied()).count(page_ids.len() as i32);
    let mut catalog = pdf.catalog(catalog_id);
    catalog.pages(tree_id);
    if o.print_shop() {
        let mut intents = catalog.output_intents();
        intents
            .push()
            .subtype(OutputIntentSubtype::PDFX)
            .output_condition_identifier(TextStr("sRGB IEC61966-2.1"))
            .output_condition(TextStr("sRGB"))
            .registry_name(TextStr("http://www.color.org"))
            .dest_output_profile(icc_id);
        intents.finish();
    }
    catalog.finish();

    let mut info = pdf.document_info(info_id);
    info.title(TextStr(&doc.title));
    info.creator(TextStr(concat!("Pokémon Inserts ", env!("CARGO_PKG_VERSION"))));
    info.producer(TextStr("pdf-writer"));
    if o.print_shop() {
        info.trapped(TrappingStatus::NotTrapped);
    }
    info.finish();
    pdf.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_sided_fills_pages_in_order() {
        let pages = layout(10, 9, false, false);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0][0], Some(0));
        assert_eq!(pages[1][0], Some(9));
        assert_eq!(pages[1][1], None);
    }

    #[test]
    fn cut_and_stack_orders_piles() {
        let (count, per) = (20, 9);
        let pages = layout(count, per, false, true);
        assert_eq!(pages.len(), 3);
        // Stack the sheets, cut, then take pile 0, pile 1, … each top to bottom.
        let mut deck = Vec::new();
        for slot in 0..per {
            for page in &pages {
                if let Some(c) = page[slot] {
                    deck.push(c);
                }
            }
        }
        assert_eq!(deck, (0..count).collect::<Vec<_>>());
    }

    #[test]
    fn spacing_controls_gaps_and_stays_centered() {
        for (no_h, no_v) in [(false, false), (true, false), (false, true), (true, true)] {
            let r: Vec<Rect4> = home_cells(Spacing { no_h_gap: no_h, no_v_gap: no_v }).iter().map(|c| c.trim).collect();
            let gx = r[1][0] - (r[0][0] + TRIM_W);
            let gy = r[3][1] - (r[0][1] + TRIM_H);
            assert!((gx - if no_h { 0.0 } else { GAP }).abs() < 1e-3);
            assert!((gy - if no_v { 0.0 } else { GAP }).abs() < 1e-3);
            let last = r[8];
            assert!((r[0][0] - (612.0 - last[0] - TRIM_W)).abs() < 1e-3);
            assert!((r[0][1] - (792.0 - last[1] - TRIM_H)).abs() < 1e-3);
        }
    }

    #[test]
    fn double_sided_pairs_match_binder_pockets() {
        let pages = layout(141, 9, true, false);
        assert_eq!(pages.len(), 16); // 8 sheets
        let (front, back) = (&pages[0], &pages[1]);
        for r in 0..3 {
            for c in 0..3 {
                // Duplex long-edge flip: paper cell (r, c) is backed by back-page cell (r, 2-c).
                let paper_back = back[r * 3 + (2 - c)];
                // The pocket at front (r, c) is seen at (r, 2-c) from the back of the binder page,
                // which is binder slot 9 + r*3 + (2-c).
                assert_eq!(front[r * 3 + c], Some(r * 3 + c));
                assert_eq!(paper_back, Some(9 + r * 3 + (2 - c)));
            }
        }
    }

    #[test]
    fn sheets_fit_inside_paper_with_marks() {
        for (i, paper) in PAPERS.iter().enumerate() {
            let o = Options { mode: Mode::Sheets, paper: i, ..Default::default() };
            let g = geometry(&o);
            assert!(g.per_page() >= 4, "{} fits {}", paper.name, g.per_page());
            for m in &g.marks {
                let pts: Vec<(f32, f32)> = match *m {
                    Mark::Line { from, to } => vec![from, to],
                    Mark::Target { cx, cy, r } => vec![(cx - r, cy - r), (cx + r, cy + r)],
                    Mark::Patch { rect: [x, y, w, h], .. } => vec![(x, y), (x + w, y + h)],
                };
                for (x, y) in pts {
                    assert!(x >= 0.0 && x <= g.page_w && y >= 0.0 && y <= g.page_h, "{} mark off page", paper.name);
                }
            }
            // Marks never touch a card's bleed.
            for m in &g.marks {
                if let Mark::Line { from, to } = *m {
                    for c in &g.cells {
                        let [x, y, w, h] = c.image;
                        let inside = |(px, py): (f32, f32)| px > x && px < x + w && py > y && py < y + h;
                        assert!(!inside(from) && !inside(to));
                    }
                }
            }
            if let Some((_, sy)) = g.slug {
                assert!(sy + SLUG_H <= g.page_h);
            }
        }
        // 12x18 fits 16 cards.
        let g = geometry(&Options { mode: Mode::Sheets, paper: 3, ..Default::default() });
        assert_eq!((g.cols, g.rows), (4, 4));
    }

    #[test]
    fn no_gutter_shares_cuts_and_clips_bleed() {
        let o = Options { mode: Mode::Sheets, paper: 3, no_gutter: true, ..Default::default() };
        let g = geometry(&o);
        // Neighbouring trims touch.
        assert!((g.cells[1].trim[0] - (g.cells[0].trim[0] + TRIM_W)).abs() < 1e-3);
        // Interior edges clip at the trim; outer edges keep the bleed.
        assert_eq!(g.cells[0].clip[0], g.cells[0].image[0]);
        assert!((g.cells[0].clip[0] + g.cells[0].clip[2] - (g.cells[0].trim[0] + TRIM_W)).abs() < 1e-3);
        // One vertical mark pair (top + bottom) per distinct trim line.
        let vertical = g.marks.iter().filter(|m| matches!(m, Mark::Line { from, to } if from.0 == to.0)).count();
        assert_eq!(vertical, 2 * (g.cols + 1));
        // Clips never overlap.
        for (i, a) in g.cells.iter().enumerate() {
            for b in &g.cells[i + 1..] {
                let ov_x = a.clip[0] + a.clip[2] - b.clip[0] > 0.01 && b.clip[0] + b.clip[2] - a.clip[0] > 0.01;
                let ov_y = a.clip[1] + a.clip[3] - b.clip[1] > 0.01 && b.clip[1] + b.clip[3] - a.clip[1] > 0.01;
                assert!(!(ov_x && ov_y));
            }
        }
        // A package exports both gutter versions plus per-card.
        let v = Options { mode: Mode::Package, ..Default::default() }.variants();
        assert_eq!(v.iter().map(|o| (o.mode, o.no_gutter)).collect::<Vec<_>>(),
            [(Mode::Sheets, false), (Mode::Sheets, true), (Mode::PerCard, false)]);
    }

    #[test]
    fn per_card_page_has_bleed_and_trim() {
        let g = geometry(&Options { mode: Mode::PerCard, ..Default::default() });
        let (trim, bleed) = g.boxes.unwrap();
        assert_eq!(trim[2], TRIM_W);
        assert_eq!(bleed[2], TRIM_W + 2.0 * BLEED);
        assert_eq!(g.marks.len(), 8);
        let g = geometry(&Options { mode: Mode::PerCard, marks: Marks { crop: false, ..Default::default() }, ..Default::default() });
        assert_eq!(g.page_w, TRIM_W + 2.0 * BLEED);
    }
}
