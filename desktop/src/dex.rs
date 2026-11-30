//! Maps a Pokémon card name ("Team Rocket's Mewtwo ex", "Mr. Mime",
//! "Nidoran ♀", "Alolan Raichu") to its National Pokédex number, using the
//! species list from PokéAPI bundled in `assets/pokedex.txt`.

use std::collections::HashMap;
use std::sync::OnceLock;

static POKEDEX: &str = include_str!("../assets/pokedex.txt");

/// first token -> [(all tokens, dex number)]
type Index = HashMap<String, Vec<(Vec<String>, u16)>>;

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut map: Index = HashMap::new();
        for line in POKEDEX.lines() {
            let mut parts = line.split_whitespace();
            let (Some(id), Some(ident)) = (parts.next(), parts.next()) else { continue };
            let Ok(id) = id.parse::<u16>() else { continue };
            let tokens: Vec<String> = ident.split('-').map(str::to_string).collect();
            map.entry(tokens[0].clone()).or_default().push((tokens, id));
        }
        map
    })
}

/// Lowercases, strips accents and punctuation, and splits into words.
fn tokenize(name: &str) -> Vec<String> {
    let mut s = String::with_capacity(name.len());
    for c in name.chars() {
        match c {
            '♀' => s.push_str(" f "),
            '♂' => s.push_str(" m "),
            '\'' | '’' | '.' | ':' => {}
            'é' | 'è' | 'ê' | 'ë' | 'É' => s.push('e'),
            'á' | 'à' | 'â' | 'ä' => s.push('a'),
            'í' | 'ì' | 'î' | 'ï' => s.push('i'),
            'ó' | 'ò' | 'ô' | 'ö' => s.push('o'),
            'ú' | 'ù' | 'û' | 'ü' => s.push('u'),
            'ñ' => s.push('n'),
            c if c.is_ascii_alphanumeric() => s.push(c.to_ascii_lowercase()),
            _ => s.push(' '),
        }
    }
    s.split_whitespace().map(str::to_string).collect()
}

/// Finds the species named in a card name. When several match, the one with
/// the most words wins ("Mr. Mime" over a hypothetical "Mime"), then the first.
pub fn lookup(card_name: &str) -> Option<u16> {
    let idx = index();
    let words = tokenize(card_name);
    let mut best: Option<(usize, u16)> = None;
    for start in 0..words.len() {
        let Some(cands) = idx.get(&words[start]) else { continue };
        for (tokens, id) in cands {
            let end = start + tokens.len();
            if end <= words.len() && words[start..end] == tokens[..] {
                if best.is_none_or(|(len, _)| tokens.len() > len) {
                    best = Some((tokens.len(), *id));
                }
            }
        }
    }
    best.map(|(_, id)| id)
}

#[cfg(test)]
mod tests {
    use super::lookup;

    #[test]
    fn finds_species_in_card_names() {
        let cases = [
            ("Bulbasaur", Some(1)),
            ("Mega Venusaur ex", Some(3)),
            ("Team Rocket's Mewtwo ex", Some(150)),
            ("Mew", Some(151)),
            ("Mr. Mime", Some(122)),
            ("Galarian Mr. Rime", Some(866)),
            ("Mime Jr.", Some(439)),
            ("Nidoran ♀", Some(29)),
            ("Nidoran♂", Some(32)),
            ("Farfetch’d", Some(83)),
            ("Flabébé", Some(669)),
            ("Type: Null", Some(772)),
            ("Ho-Oh ex", Some(250)),
            ("Porygon-Z", Some(474)),
            ("Porygon2", Some(233)),
            ("Alolan Raichu", Some(26)),
            ("Pikachu & Zekrom-GX", Some(25)),
            ("Iron Valiant ex", Some(1006)),
            ("Tapu Koko", Some(785)),
            ("Lt. Surge's Raichu", Some(26)),
            ("Rare Candy", None),
        ];
        for (name, want) in cases {
            assert_eq!(lookup(name), want, "{name}");
        }
    }
}
