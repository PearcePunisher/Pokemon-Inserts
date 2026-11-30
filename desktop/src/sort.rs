//! Orders the cards of one or more sets for printing.

use crate::scrape::Card;
use std::cmp::Ordering;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SortBy {
    /// Set (by release date), then card number.
    #[default]
    SetNumber,
    /// National Pokédex number; Trainers and Energy go last.
    Pokedex,
    /// Card name A–Z.
    Name,
    /// Pokémon by energy type (Grass, Fire, …), then Trainers, then Energy.
    Type,
    /// Common → Uncommon → Rare → … → Hyper Rare.
    Rarity,
}

impl SortBy {
    pub const ALL: [SortBy; 5] =
        [SortBy::SetNumber, SortBy::Pokedex, SortBy::Name, SortBy::Type, SortBy::Rarity];

    pub fn label(self) -> &'static str {
        match self {
            SortBy::SetNumber => "Set & card number",
            SortBy::Pokedex => "Pokédex number",
            SortBy::Name => "Name (A–Z)",
            SortBy::Type => "Type (Grass, Fire, Water…)",
            SortBy::Rarity => "Rarity",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct SortOptions {
    pub by: SortBy,
    /// Put the newest sets first when ordering by set.
    pub newest_first: bool,
}

/// Splits "TG05" / "102a" / "SV001" into (prefix, number, suffix) so that
/// plain numbers come first, then each prefixed subset in numeric order.
fn number_key(n: &str) -> (String, u32, String) {
    let digits_at = n.find(|c: char| c.is_ascii_digit());
    let Some(start) = digits_at else { return (n.to_ascii_uppercase(), u32::MAX, String::new()) };
    let rest = &n[start..];
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let num = rest[..end].parse().unwrap_or(u32::MAX);
    (n[..start].to_ascii_uppercase(), num, rest[end..].to_string())
}

fn set_order(a: &Card, b: &Card, newest_first: bool) -> Ordering {
    // Unknown dates (0) always go last.
    let date = match (a.release, b.release) {
        (0, 0) => Ordering::Equal,
        (0, _) => Ordering::Greater,
        (_, 0) => Ordering::Less,
        (x, y) if newest_first => y.cmp(&x),
        (x, y) => x.cmp(&y),
    };
    date.then_with(|| a.set_code.cmp(&b.set_code))
}

fn set_then_number(a: &Card, b: &Card, newest_first: bool) -> Ordering {
    set_order(a, b, newest_first).then_with(|| number_key(&a.number).cmp(&number_key(&b.number)))
}

fn type_rank(c: &Card) -> u8 {
    const ENERGY_ORDER: &str = "GRWLPFDMNCY";
    if let Some(e) = c.energy {
        return ENERGY_ORDER.find(e).unwrap_or(ENERGY_ORDER.len()) as u8;
    }
    let k = c.kind.to_ascii_lowercase();
    20 + if k.contains("item") {
        0
    } else if k.contains("tool") {
        1
    } else if k.contains("supporter") {
        2
    } else if k.contains("stadium") {
        3
    } else if k.contains("energy") {
        10
    } else {
        5
    }
}

fn rarity_rank(r: &str) -> usize {
    const ORDER: [&str; 22] = [
        "common",
        "uncommon",
        "rare",
        "rare holo",
        "promo",
        "double rare",
        "ace spec rare",
        "radiant rare",
        "amazing rare",
        "shiny rare",
        "illustration rare",
        "trainer gallery",
        "rare holo v",
        "rare holo vmax",
        "rare holo vstar",
        "ultra rare",
        "shiny ultra rare",
        "special illustration rare",
        "rare rainbow",
        "secret rare",
        "hyper rare",
        "mega hyper rare",
    ];
    let r = r.to_ascii_lowercase();
    ORDER.iter().position(|o| *o == r).unwrap_or(ORDER.len())
}

pub fn sort_cards(cards: &mut [Card], opts: SortOptions) {
    let nf = opts.newest_first;
    cards.sort_by(|a, b| {
        let primary = match opts.by {
            SortBy::SetNumber => Ordering::Equal,
            SortBy::Pokedex => match (a.dex, b.dex) {
                (Some(x), Some(y)) => x.cmp(&y),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => type_rank(a).cmp(&type_rank(b)),
            },
            SortBy::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortBy::Type => type_rank(a)
                .cmp(&type_rank(b))
                .then_with(|| a.dex.unwrap_or(u16::MAX).cmp(&b.dex.unwrap_or(u16::MAX))),
            SortBy::Rarity => rarity_rank(&a.rarity).cmp(&rarity_rank(&b.rarity)),
        };
        primary.then_with(|| set_then_number(a, b, nf))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(set: &str, release: u32, number: &str, name: &str, energy: Option<char>, dex: Option<u16>) -> Card {
        Card {
            set_code: set.into(),
            set_name: set.into(),
            number: number.into(),
            name: name.into(),
            energy,
            kind: if energy.is_some() { "Basic".into() } else { "Item".into() },
            rarity: "Common".into(),
            release,
            dex,
            image_urls: vec![],
        }
    }

    fn order(cards: &[Card]) -> Vec<String> {
        cards.iter().map(|c| format!("{}-{}", c.set_code, c.number)).collect()
    }

    #[test]
    fn set_and_number_order() {
        let mut cards = vec![
            card("NEW", 20260101, "TG02", "a", None, None),
            card("NEW", 20260101, "10", "b", None, None),
            card("OLD", 20200101, "2", "c", None, None),
            card("NEW", 20260101, "TG01", "d", None, None),
            card("NEW", 20260101, "9", "e", None, None),
            card("URL", 0, "1", "f", None, None),
        ];
        sort_cards(&mut cards, SortOptions::default());
        assert_eq!(order(&cards), ["OLD-2", "NEW-9", "NEW-10", "NEW-TG01", "NEW-TG02", "URL-1"]);
        sort_cards(&mut cards, SortOptions { by: SortBy::SetNumber, newest_first: true });
        assert_eq!(order(&cards)[0], "NEW-9");
        assert_eq!(order(&cards)[5], "URL-1");
    }

    #[test]
    fn pokedex_order_puts_trainers_last() {
        let mut cards = vec![
            card("A", 1, "1", "Rare Candy", None, None),
            card("A", 1, "2", "Mew", Some('P'), Some(151)),
            card("B", 2, "1", "Bulbasaur", Some('G'), Some(1)),
            card("A", 1, "3", "Bulbasaur", Some('G'), Some(1)),
        ];
        sort_cards(&mut cards, SortOptions { by: SortBy::Pokedex, newest_first: false });
        assert_eq!(order(&cards), ["A-3", "B-1", "A-2", "A-1"]);
    }
}
