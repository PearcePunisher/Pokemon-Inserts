//! Fetches data from Limitless TCG:
//! - the list of sets (https://limitlesstcg.com/cards), grouped by era;
//! - a set's cards via its list view, which carries number, name, type,
//!   rarity and image URL for every card on a single page.

#[cfg(feature = "desktop")]
use anyhow::Context;
use anyhow::{anyhow, bail, Result};
#[cfg(feature = "desktop")]
use image::DynamicImage;
#[cfg(feature = "desktop")]
use reqwest::blocking::Client;
#[cfg(feature = "desktop")]
use reqwest::Url;
use scraper::{ElementRef, Html, Selector};
#[cfg(feature = "desktop")]
use std::time::Duration;

pub const BASE: &str = "https://limitlesstcg.com";

#[derive(Clone, Debug)]
pub struct Card {
    /// Code of the set the card belongs to, e.g. "DLR".
    pub set_code: String,
    /// Full set name, e.g. "Delta Reign" (falls back to the code).
    pub set_name: String,
    /// Number exactly as printed on the site, e.g. "1" or "TG05".
    pub number: String,
    pub name: String,
    /// Energy type letter for Pokémon (G, R, W, L, P, F, D, M, N, C, Y);
    /// `None` for Trainers and Energy cards.
    pub energy: Option<char>,
    /// Card kind as listed: "Basic", "Stage 1", "Item", "Supporter", …
    pub kind: String,
    pub rarity: String,
    /// Set release date as yyyymmdd, 0 when unknown.
    pub release: u32,
    /// National Pokédex number, when the card is a Pokémon we recognise.
    pub dex: Option<u16>,
    /// Candidate image URLs, best quality first.
    pub image_urls: Vec<String>,
}

impl Card {
    /// Number as shown on inserts: purely numeric numbers are zero-padded to 3.
    pub fn display_number(&self) -> String {
        match self.number.parse::<u32>() {
            Ok(n) => format!("{n:03}"),
            Err(_) => self.number.clone(),
        }
    }

    /// Stable identity across sorting and set combinations.
    pub fn key(&self) -> String {
        format!("{}/{}", self.set_code, self.number)
    }

    /// Short label for lists and logs, e.g. "DLR 001 Heracross".
    pub fn label(&self) -> String {
        format!("{} {} {}", self.set_code, self.display_number(), self.name)
    }
}

#[derive(Clone, Debug)]
pub struct CardSet {
    pub code: String,
    pub title: String,
    pub cards: Vec<Card>,
}

/// One row of the Limitless sets table.
#[derive(Clone, Debug, PartialEq)]
pub struct SetInfo {
    pub code: String,
    pub name: String,
    /// Era heading, e.g. "Scarlet & Violet".
    pub era: String,
    /// yyyymmdd. Promo sets have no date on the site; they get the newest
    /// date in their era so they sort at the end of it.
    pub release: u32,
    /// True when the site listed no date (promo collections).
    pub undated: bool,
    pub count: usize,
}

impl SetInfo {
    pub fn url(&self) -> String {
        format!("{BASE}/cards/{}", self.code)
    }

    /// "06 Nov 2026" style date for display.
    pub fn date_label(&self) -> String {
        if self.undated || self.release == 0 {
            return String::new();
        }
        const MONTHS: [&str; 12] =
            ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let (y, m, d) = (self.release / 10000, (self.release / 100) % 100, self.release % 100);
        format!("{d:02} {} {y}", MONTHS[(m as usize).clamp(1, 12) - 1])
    }
}

#[cfg(feature = "desktop")]
pub fn client() -> Result<Client> {
    Ok(Client::builder()
        .user_agent("Mozilla/5.0 (compatible; PokemonInserts/0.5)")
        .timeout(Duration::from_secs(30))
        .build()?)
}

fn sel(s: &str) -> Selector {
    Selector::parse(s).expect("valid selector")
}

fn text_of(el: ElementRef) -> String {
    el.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Parses "06 Nov 26" into yyyymmdd.
fn parse_date(s: &str) -> Option<u32> {
    let mut it = s.split_whitespace();
    let d: u32 = it.next()?.parse().ok()?;
    let mon = it.next()?.to_ascii_lowercase();
    let yy: u32 = it.next()?.parse().ok()?;
    const MONTHS: [&str; 12] =
        ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let m = MONTHS.iter().position(|x| mon.starts_with(x))? as u32 + 1;
    let y = match yy {
        0..=89 => 2000 + yy,
        90..=99 => 1900 + yy,
        _ => yy,
    };
    Some(y * 10000 + m * 100 + d)
}

/// Fetches the list of all sets, newest era first, as shown on the site.
#[cfg(feature = "desktop")]
pub fn fetch_set_list(client: &Client) -> Result<Vec<SetInfo>> {
    let html = client.get(format!("{BASE}/cards")).send()?.error_for_status()?.text()?;
    parse_set_list(&html)
}

pub fn parse_set_list(html: &str) -> Result<Vec<SetInfo>> {
    let doc = Html::parse_document(html);
    let row_sel = sel("table.sets-table tr");
    let heading_sel = sel("th.sub-heading");
    let td_sel = sel("td");
    let code_sel = sel("span.code");

    let mut era = String::new();
    let mut sets: Vec<SetInfo> = Vec::new();
    for row in doc.select(&row_sel) {
        if let Some(h) = row.select(&heading_sel).next() {
            era = text_of(h);
            continue;
        }
        let tds: Vec<_> = row.select(&td_sel).collect();
        if tds.len() < 3 {
            continue;
        }
        let Some(code_el) = tds[0].select(&code_sel).next() else { continue };
        let code = text_of(code_el);
        let full = text_of(tds[0]);
        let name = full.strip_suffix(&code).unwrap_or(&full).trim().to_string();
        let date = parse_date(&text_of(tds[1]));
        let count = text_of(tds[2])
            .split_whitespace()
            .next()
            .and_then(|n| n.replace(',', "").parse().ok())
            .unwrap_or(0);
        sets.push(SetInfo {
            code,
            name,
            era: era.clone(),
            release: date.unwrap_or(0),
            undated: date.is_none(),
            count,
        });
    }
    if sets.is_empty() {
        bail!("Couldn't read the set list from Limitless TCG.");
    }
    // Undated promo sets take the newest date in their era.
    let eras: Vec<String> = sets.iter().map(|s| s.era.clone()).collect();
    for i in 0..sets.len() {
        if sets[i].undated {
            sets[i].release = sets
                .iter()
                .zip(&eras)
                .filter(|(_, e)| **e == eras[i])
                .map(|(s, _)| s.release)
                .max()
                .unwrap_or(0);
        }
    }
    Ok(sets)
}

/// Validates and normalizes a Limitless TCG cards URL (set or search) to list view.
pub fn normalize_url(input_url: &str) -> Result<(String, String)> {
    let raw = input_url.trim();
    if raw.is_empty() {
        bail!("Paste a Limitless TCG set or search URL");
    }
    let with_scheme = if raw.starts_with("http://") || raw.starts_with("https://") {
        raw.to_string()
    } else {
        format!("https://{raw}")
    };
    let rest = with_scheme
        .strip_prefix("https://")
        .or_else(|| with_scheme.strip_prefix("http://"))
        .ok_or_else(|| anyhow!("That doesn't look like a valid URL"))?;
    let (host, path_and_query) = rest.split_once('/').unwrap_or((rest, ""));
    let host_only = host.split(':').next().unwrap_or("");
    if !(host_only.eq_ignore_ascii_case("limitlesstcg.com")
        || host_only.to_ascii_lowercase().ends_with(".limitlesstcg.com"))
    {
        bail!("Please use a limitlesstcg.com cards URL, e.g. https://limitlesstcg.com/cards/DLR");
    }
    let (path, query) = path_and_query.split_once('?').unwrap_or((path_and_query, ""));
    if !path.starts_with("cards") {
        bail!("Please use a limitlesstcg.com/cards URL, e.g. https://limitlesstcg.com/cards/DLR");
    }
    let code = path
        .split('/')
        .rfind(|p| !p.is_empty())
        .unwrap_or("set")
        .to_uppercase();
    let mut pairs: Vec<&str> = query
        .split('&')
        .filter(|p| !p.is_empty() && !p.starts_with("display="))
        .collect();
    pairs.push("display=list");
    let normalized = format!("https://{host_only}/{path}?{}", pairs.join("&"));
    Ok((normalized, code))
}

/// Fetches all cards on a Limitless set or search URL (forced to list view).
#[cfg(feature = "desktop")]
pub fn fetch_set(client: &Client, input_url: &str) -> Result<CardSet> {
    let mut url = Url::parse(input_url.trim()).context("That doesn't look like a valid URL")?;
    if !url.host_str().unwrap_or("").ends_with("limitlesstcg.com") {
        bail!("Please use a limitlesstcg.com cards URL, e.g. https://limitlesstcg.com/cards/DLR");
    }
    // Force the list display, keeping any other query parameters (searches etc.).
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(k, _)| k != "display")
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    url.query_pairs_mut().clear().extend_pairs(pairs).append_pair("display", "list");

    let code = url
        .path_segments()
        .and_then(|s| s.filter(|p| !p.is_empty()).last())
        .unwrap_or("set")
        .to_uppercase();

    let html = client.get(url.clone()).send()?.error_for_status()?.text()?;
    let (title, cards) = parse_card_list(&html, &code)?;
    Ok(CardSet { code, title, cards })
}

pub fn parse_card_list(html: &str, fallback_code: &str) -> Result<(String, Vec<Card>)> {
    let doc = Html::parse_document(html);
    let title = doc
        .select(&sel("title"))
        .next()
        .map(|t| t.text().collect::<String>())
        .map(|t| t.split(" – ").next().unwrap_or(&t).trim().to_string())
        .unwrap_or_else(|| fallback_code.to_string());

    let row_sel = sel("table.card-list tr[data-hover]");
    let td_sel = sel("td");
    let symbol_sel = sel(".ptcg-symbol");
    let set_sel = sel(".card-set[data-tooltip]");

    let mut cards = Vec::new();
    for row in doc.select(&row_sel) {
        let hover = row.value().attr("data-hover").unwrap_or_default();
        let tds: Vec<_> = row.select(&td_sel).collect();
        if tds.len() < 3 {
            continue;
        }
        let (number, name) = (text_of(tds[1]), text_of(tds[2]));
        if number.is_empty() || hover.is_empty() {
            continue;
        }
        let set_code = Some(text_of(tds[0]))
            .filter(|c| !c.is_empty() && !c.contains(' '))
            .unwrap_or_else(|| fallback_code.to_string());
        let set_name = tds[0]
            .select(&set_sel)
            .next()
            .and_then(|e| e.value().attr("data-tooltip"))
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| set_code.clone());
        let (energy, kind) = match tds.get(3) {
            Some(td) => {
                let energy = td.select(&symbol_sel).next().and_then(|s| text_of(s).chars().next());
                let full = text_of(*td);
                let kind = match energy {
                    Some(_) => full.get(1..).unwrap_or("").trim().to_string(),
                    None => full,
                };
                (energy, kind)
            }
            None => (None, String::new()),
        };
        let rarity = tds.get(4).map(|td| text_of(*td)).unwrap_or_default();
        let dex = energy.and_then(|_| crate::dex::lookup(&name));
        cards.push(Card {
            set_code,
            set_name,
            number,
            name,
            energy,
            kind,
            rarity,
            release: 0,
            dex,
            image_urls: image_candidates(hover),
        });
    }

    if cards.is_empty() {
        bail!("No cards found on that page. Is it a Limitless TCG set or search URL?");
    }
    Ok((title, cards))
}

/// The list view links tiny `_XS` thumbnails; prefer the large scan.
fn image_candidates(url: &str) -> Vec<String> {
    if url.contains("_XS.") {
        ["_LG.", "_SM.", "_XS."].iter().map(|s| url.replace("_XS.", s)).collect()
    } else {
        vec![url.to_string()]
    }
}

#[cfg(feature = "desktop")]
pub fn download_image(client: &Client, card: &Card) -> Result<DynamicImage> {
    let mut last_err = anyhow!("no image URL");
    for url in &card.image_urls {
        match client.get(url).send().and_then(|r| r.error_for_status()) {
            Ok(resp) => {
                let bytes = resp.bytes()?;
                return image::load_from_memory(&bytes).context("could not decode image");
            }
            Err(e) => last_err = e.into(),
        }
    }
    Err(last_err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dates() {
        assert_eq!(parse_date("06 Nov 26"), Some(20261106));
        assert_eq!(parse_date("09 Jan 99"), Some(19990109));
        assert_eq!(parse_date(""), None);
    }

    #[test]
    fn parses_set_table() {
        let html = r#"<table class="data-table sets-table striped"><tbody>
            <tr><th>Name</th></tr>
            <tr><th class="sub-heading" colspan="5">Mega</th></tr>
            <tr><td><a href="/cards/DLR"><img class="set" alt="DLR"> Delta Reign <span class="code annotation">DLR</span></a></td>
                <td><a>06 Nov 26</a></td><td><a>141 <span>20.57%</span></a></td></tr>
            <tr><td><a href="/cards/MEP"><img alt="MEP"> Mega Promos <span class="code annotation">MEP</span></a></td>
                <td><a></a></td><td><a>117 <span>38.46%</span></a></td></tr>
            <tr><th class="sub-heading" colspan="5">Scarlet &amp; Violet</th></tr>
            <tr><td><a> Scarlet &amp; Violet <span class="code annotation">SVI</span></a></td>
                <td><a>31 Mar 23</a></td><td><a>258</a></td></tr>
            </tbody></table>"#;
        let sets = parse_set_list(html).unwrap();
        assert_eq!(sets.len(), 3);
        assert_eq!(sets[0].code, "DLR");
        assert_eq!(sets[0].name, "Delta Reign");
        assert_eq!(sets[0].era, "Mega");
        assert_eq!(sets[0].count, 141);
        assert!(sets[1].undated);
        assert_eq!(sets[1].release, 20261106);
        assert_eq!(sets[2].name, "Scarlet & Violet");
        assert_eq!(sets[2].era, "Scarlet & Violet");
    }

    #[test]
    fn parses_card_rows() {
        let html = r#"<title>Delta Reign – Limitless</title><table class="data-table card-list"><tbody>
            <tr data-hover="https://x/DLR_001_R_EN_XS.png">
              <td><span class="card-set" data-tooltip="Delta Reign">DLR</span></td><td><a>1</a></td><td><a>Heracross</a></td>
              <td><a><span class="ptcg-symbol">G</span> Basic</a></td><td><a> Common </a></td></tr>
            <tr data-hover="https://x/DLR_120_R_EN_XS.png">
              <td><span class="card-set">DLR</span></td><td><a>120</a></td><td><a>Boss&#039;s Orders</a></td>
              <td><a>Supporter</a></td><td><a>Uncommon</a></td></tr>
            </tbody></table>"#;
        let (title, cards) = parse_card_list(html, "X").unwrap();
        assert_eq!(title, "Delta Reign");
        assert_eq!(cards[0].set_name, "Delta Reign");
        assert_eq!(cards[1].set_name, "DLR");
        assert_eq!(cards[0].energy, Some('G'));
        assert_eq!(cards[0].kind, "Basic");
        assert_eq!(cards[0].rarity, "Common");
        assert_eq!(cards[0].dex, Some(214));
        assert_eq!(cards[0].image_urls[0], "https://x/DLR_001_R_EN_LG.png");
        assert_eq!(cards[1].energy, None);
        assert_eq!(cards[1].kind, "Supporter");
        assert_eq!(cards[1].name, "Boss's Orders");
        assert_eq!(cards[1].dex, None);
    }

    #[test]
    fn normalizes_limitless_urls() {
        let (u, code) = normalize_url("https://limitlesstcg.com/cards/DLR").unwrap();
        assert_eq!(u, "https://limitlesstcg.com/cards/DLR?display=list");
        assert_eq!(code, "DLR");

        let (u, code) = normalize_url("limitlesstcg.com/cards?q=pikachu").unwrap();
        assert_eq!(u, "https://limitlesstcg.com/cards?q=pikachu&display=list");
        assert_eq!(code, "CARDS");

        assert!(normalize_url("https://example.com/cards/DLR").is_err());
    }
}
