//! Draws a single insert. Everything is expressed at 300 DPI (750x1050 px for
//! a 2.5" x 3.5" card) and multiplied by `scale`, so the live preview can
//! render the exact same design at a smaller size.

use crate::scrape::Card;
use crate::text::{fit_lines, fonts, Line, INK, WHITE};
use image::imageops::{self, FilterType};
use image::{DynamicImage, Rgba, RgbaImage, RgbImage};

/// Trim size at 300 DPI.
pub const CARD_W: u32 = 750;
pub const CARD_H: u32 = 1050;
const CORNER_RADIUS: f32 = 40.0;
/// 1/8" at 300 DPI, rounded to whole pixels.
pub const BLEED_PX: u32 = 38;
/// Print-shop outline sits this far inside the trim (≈ 0.1").
const SAFE_INSET: f32 = 30.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// Blurred card art with the number on top.
    Art,
    /// White insert with an outline, number and name only.
    PrinterFriendly,
}

/// How the set is labelled near the bottom of the insert.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SetLabel {
    /// "JTG"
    Code,
    /// "Journey Together"
    Name,
    /// "JTG - Journey Together"
    Both,
}

impl SetLabel {
    pub fn text(self, card: &Card) -> String {
        match self {
            SetLabel::Code => card.set_code.clone(),
            SetLabel::Name => card.set_name.clone(),
            SetLabel::Both if card.set_name == card.set_code => card.set_code.clone(),
            SetLabel::Both => format!("{} - {}", card.set_code, card.set_name),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct RenderSettings {
    pub style: Style,
    /// Blur strength (Gaussian sigma at 300 DPI). Art style only.
    pub blur: f32,
    pub show_name: bool,
    pub show_set: bool,
    pub set_label: SetLabel,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self { style: Style::Art, blur: 20.0, show_name: false, show_set: false, set_label: SetLabel::Code }
    }
}

/// How the insert is cut.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Frame {
    /// Home printing: rounded corners, no bleed (transparent outside the card).
    Rounded,
    /// Print shop: square, with 1/8" bleed around the trim on every side.
    Bleed,
}

impl Frame {
    pub fn bleed_px(self) -> u32 {
        match self {
            Frame::Rounded => 0,
            Frame::Bleed => BLEED_PX,
        }
    }
    /// Full image size at 300 DPI, including bleed.
    pub fn size(self) -> (u32, u32) {
        let b = self.bleed_px();
        (CARD_W + 2 * b, CARD_H + 2 * b)
    }
}

/// Renders an insert. `art` may be `None` for the printer-friendly style.
/// Returns RGBA; with `Frame::Rounded`, alpha follows the rounded card shape.
pub fn render(
    card: &Card,
    art: Option<&DynamicImage>,
    s: &RenderSettings,
    frame: Frame,
    scale: f32,
    fast: bool,
) -> RgbaImage {
    let (fw, fh) = frame.size();
    let w = (fw as f32 * scale).round() as u32;
    let h = (fh as f32 * scale).round() as u32;
    let off = frame.bleed_px() as f32 * scale;
    let (tw, th) = (CARD_W as f32 * scale, CARD_H as f32 * scale);
    let f = fonts();
    let number = card.display_number();

    let mut img = match (s.style, art) {
        (Style::Art, Some(art)) => {
            let filter = if fast { FilterType::Triangle } else { FilterType::Lanczos3 };
            // Cover the whole canvas (bleed included) without distorting.
            let base = art.resize_to_fill(w, h, filter).to_rgba8();
            if s.blur > 0.05 {
                imageops::fast_blur(&base, s.blur * scale)
            } else {
                base
            }
        }
        _ => RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255])),
    };

    let cx = w as f32 / 2.0;
    let at = |frac: f32| off + th * frac;
    match s.style {
        Style::Art => {
            let num = Line::new(&number, &[&f.pokemon, &f.sans], 160.0 * scale);
            let num_y = if s.show_name { at(0.42) } else { at(0.5) };
            num.draw_centered(&mut img, cx, num_y, WHITE, Some((INK, 5.0 * scale)));
            if s.show_name {
                draw_name(&mut img, &card.name, tw, at(0.62), scale, WHITE, Some((INK, 3.5 * scale)));
            }
            if s.show_set {
                draw_set(&mut img, &s.set_label.text(card), tw, off + th - 80.0 * scale, scale, WHITE, Some((INK, 2.5 * scale)));
            }
        }
        Style::PrinterFriendly => {
            let num = Line::new(&number, &[&f.pokemon, &f.sans], 190.0 * scale);
            let num_y = if s.show_name { at(0.38) } else { at(0.5) };
            num.draw_centered(&mut img, cx, num_y, INK, None);
            if s.show_name {
                draw_name(&mut img, &card.name, tw, at(0.62), scale, INK, None);
            }
            if s.show_set {
                draw_set(&mut img, &s.set_label.text(card), tw, off + th - 80.0 * scale, scale, [110, 110, 110], None);
            }
        }
    }

    let outline = s.style == Style::PrinterFriendly;
    match frame {
        Frame::Rounded => apply_shape(&mut img, [0.0, 0.0, tw, th], CORNER_RADIUS * scale, scale, outline, true),
        Frame::Bleed if outline => {
            // Square cut: keep a decorative outline safely inside the trim.
            let i = off + SAFE_INSET * scale;
            let r = (CORNER_RADIUS - SAFE_INSET * 0.5).max(10.0) * scale;
            apply_shape(&mut img, [i, i, tw - 2.0 * SAFE_INSET * scale, th - 2.0 * SAFE_INSET * scale], r, scale, true, false);
        }
        Frame::Bleed => {}
    }
    img
}

fn draw_name(
    img: &mut RgbaImage,
    name: &str,
    trim_w: f32,
    cy: f32,
    scale: f32,
    fill: [u8; 3],
    stroke: Option<([u8; 3], f32)>,
) {
    let f = fonts();
    let max_w = trim_w * 0.82;
    let (lines, px) = fit_lines(name, &[&f.sans], 70.0 * scale, 34.0 * scale, max_w, 3);
    let spacing = px * 1.2;
    let n = lines.len() as f32;
    for (i, line) in lines.iter().enumerate() {
        let y = cy + (i as f32 - (n - 1.0) / 2.0) * spacing;
        line.draw_centered(img, img.width() as f32 / 2.0, y, fill, stroke);
    }
}

/// Set label near the bottom: one line, shrunk to fit (two lines for long names).
fn draw_set(
    img: &mut RgbaImage,
    text: &str,
    trim_w: f32,
    cy: f32,
    scale: f32,
    fill: [u8; 3],
    stroke: Option<([u8; 3], f32)>,
) {
    let f = fonts();
    let (lines, px) = fit_lines(text, &[&f.sans], 36.0 * scale, 22.0 * scale, trim_w * 0.78, 2);
    let spacing = px * 1.2;
    let n = lines.len() as f32;
    for (i, line) in lines.iter().enumerate() {
        // Grow upwards so the last line stays clear of the bottom edge.
        let y = cy - (n - 1.0 - i as f32) * spacing;
        line.draw_centered(img, img.width() as f32 / 2.0, y, fill, stroke);
    }
}

/// Draws an outline along the rounded rectangle `rect` (x, y, w, h) and/or
/// clears alpha outside it.
fn apply_shape(img: &mut RgbaImage, rect: [f32; 4], r: f32, scale: f32, outline: bool, clip: bool) {
    let [rx, ry, rw, rh] = rect;
    let stroke = (5.0 * scale).max(1.0);
    let outline_color = [70u8, 70, 70];
    for (x, y, p) in img.enumerate_pixels_mut() {
        let d = rounded_rect_sdf(x as f32 + 0.5 - rx, y as f32 + 0.5 - ry, rw, rh, r);
        let outer = (0.5 - d).clamp(0.0, 1.0);
        if outline {
            let ring = outer - (0.5 - (d + stroke)).clamp(0.0, 1.0);
            for k in 0..3 {
                p[k] = (p[k] as f32 * (1.0 - ring) + outline_color[k] as f32 * ring).round() as u8;
            }
        }
        if clip {
            p[3] = (outer * 255.0).round() as u8;
        }
    }
}

/// Signed distance from a point to the edge of a w x h rounded rectangle.
fn rounded_rect_sdf(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let qx = (x - w / 2.0).abs() - (w / 2.0 - r);
    let qy = (y - h / 2.0).abs() - (h / 2.0 - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// Flattens onto white paper for printing.
pub fn on_white(img: &RgbaImage) -> RgbImage {
    RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y);
        let a = p[3] as f32 / 255.0;
        let mix = |c: u8| (c as f32 * a + 255.0 * (1.0 - a)).round() as u8;
        image::Rgb([mix(p[0]), mix(p[1]), mix(p[2])])
    })
}
