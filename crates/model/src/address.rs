//! The addresses of the site. The builder writes a file for each of them, and the app reads and makes them.
use crate::site::Site;
use std::collections::BTreeMap;
use unicode_normalization::UnicodeNormalization;

/// Change both when the site moves to a domain of its own: then BASE is "/".
pub const ORIGIN: &str = "https://flafliflo.github.io";
pub const BASE: &str = "/serie-a-reality-check/";

pub const LANGUAGES: [&str; 3] = ["en", "de", "it"];

/// Page, then its word in English, German and Italian. A list and its entries share a word.
const PAGES: [(&str, [&str; 3]); 9] = [
    ("season", ["season", "saison", "stagione"]),
    ("matches", ["games", "spiele", "partite"]),
    ("forecast", ["forecast", "prognose", "previsione"]),
    ("players", ["players", "spieler", "giocatori"]),
    ("team", ["clubs", "klubs", "squadre"]),
    ("transfers", ["transfers", "transfers", "mercato"]),
    ("moments", ["moments", "momente", "momenti"]),
    ("duel", ["duel", "duell", "duello"]),
    ("method", ["method", "methode", "metodo"]),
];

/// What an address names. The entries of a page are still written as in the address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    /// Position in `LANGUAGES`, if the address has one.
    pub lang: Option<usize>,
    /// Id of the competition, empty on the front page.
    pub league: String,
    pub page: String,
    pub args: Vec<String>,
}

/// "1. FC Köln" becomes "1-fc-koln".
pub fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.to_lowercase().nfkd() {
        match c {
            'a'..='z' | '0'..='9' => out.push(c),
            'ß' => out.push_str("ss"),
            'ø' => out.push('o'),
            'æ' => out.push_str("ae"),
            'œ' => out.push_str("oe"),
            'đ' | 'ð' => out.push('d'),
            'ł' => out.push('l'),
            'ı' => out.push('i'),
            'þ' => out.push_str("th"),
            'ə' => out.push('e'),
            ' ' | '-' | '\u{2013}' | '/' | '_' | '.' if !out.ends_with('-') && !out.is_empty() => out.push('-'),
            _ => {}
        }
    }
    out.trim_end_matches('-').into()
}

/// The path of a page. `entry` comes from `Slugs`, further parts stay as they are.
pub fn path(lang: usize, league: &str, page: &str, rest: &[&str]) -> String {
    let mut out = format!("{BASE}{}/", LANGUAGES[lang]);
    let word = match page {
        "home" => None,
        "player" => Some("players"),
        "match" => Some("matches"),
        other => Some(other),
    };
    let word = word.map(|p| PAGES.iter().find(|x| x.0 == p).map_or(p, |x| x.1[lang]));
    for part in [Some(league), word].into_iter().flatten().chain(rest.iter().copied()).filter(|p| !p.is_empty()) {
        out.push_str(part);
        out.push('/');
    }
    out
}

pub fn read(path: &str) -> Place {
    let mut parts = path.strip_prefix(BASE).unwrap_or(path.trim_start_matches('/')).split('/').filter(|p| !p.is_empty() && *p != "index.html" && *p != "404.html").peekable();
    let lang = parts.peek().and_then(|p| LANGUAGES.iter().position(|l| l == p));
    if lang.is_some() {
        parts.next();
    }
    let league = parts.next().unwrap_or("").to_string();
    let Some(word) = parts.next() else { return Place { lang, league, page: "home".into(), args: vec![] } };
    let args: Vec<String> = parts.map(String::from).collect();
    // Any language is understood, so that a mixed address still leads somewhere.
    let known = PAGES.iter().find(|p| lang.is_some_and(|l| p.1[l] == word)).or_else(|| PAGES.iter().find(|p| p.1.contains(&word)));
    let page = match known.map(|p| p.0) {
        Some("players") if !args.is_empty() => "player",
        Some("matches") if !args.is_empty() => "match",
        Some(p) => p,
        None => "missing",
    };
    Place { lang, league, page: page.into(), args }
}

/// Readable names of clubs, players and games in addresses, in both directions.
#[derive(Default)]
pub struct Slugs {
    by_id: BTreeMap<String, String>,
    ids: [BTreeMap<String, String>; 3],
}

impl Slugs {
    pub fn new(site: &Site) -> Slugs {
        let mut s = Slugs::default();
        for t in &site.teams {
            s.add(0, &t.id, slug(&t.name));
        }
        // Who is still at the club gets the plain name when two players share it.
        let mut players: Vec<_> = site.players.iter().collect();
        players.sort_by_key(|p| (p.left, &p.id));
        for p in players {
            let plain = slug(&p.name);
            let plain = if plain.is_empty() { "player".into() } else { plain };
            let long = format!("{plain}-{}", s.by_id.get(&p.team).cloned().unwrap_or_default());
            let free = [plain, long].into_iter().find(|x| !s.ids[1].contains_key(x));
            let name = free.unwrap_or_else(|| slug(&p.id.replace([':', '(', ')'], " ")));
            s.add(1, &p.id, name);
        }
        for m in &site.matches {
            let pair = format!("{}-{}", s.by_id[&m.home], s.by_id[&m.away]);
            s.add(2, &m.id, pair);
        }
        s
    }

    fn add(&mut self, kind: usize, id: &str, slug: String) {
        self.by_id.insert(id.into(), slug.clone());
        self.ids[kind].insert(slug, id.into());
    }

    /// An id without a name in the addresses comes back unchanged.
    pub fn of<'a>(&'a self, id: &'a str) -> &'a str {
        self.by_id.get(id).map_or(id, String::as_str)
    }

    /// The id behind the first part after a page's name.
    pub fn id<'a>(&'a self, page: &str, slug: &'a str) -> &'a str {
        let kind = match page {
            "team" => 0,
            "player" | "duel" => 1,
            "match" => 2,
            _ => return slug,
        };
        self.ids[kind].get(slug).map_or(slug, String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_plain_letters() {
        for (name, expected) in [("1. FC Köln", "1-fc-koln"), ("Ísak Bergmann Jóhannesson", "isak-bergmann-johannesson"), ("Martin Ødegaard", "martin-odegaard"), ("N'Golo Kanté", "ngolo-kante"), ("Weiß / Groß", "weiss-gross")] {
            assert_eq!(slug(name), expected);
        }
    }

    #[test]
    fn addresses_are_read_as_they_are_written() {
        for (page, rest) in [("home", vec![]), ("matches", vec![]), ("match", vec!["bologna-juventus"]), ("players", vec![]), ("player", vec!["harry-kane"]), ("team", vec!["dortmund"]), ("forecast", vec!["play"]), ("duel", vec!["harry-kane", "BVB", "home"])] {
            for lang in 0..3 {
                let place = read(&path(lang, "bundesliga", page, &rest));
                assert_eq!((place.lang, place.league.as_str(), place.page.as_str(), place.args), (Some(lang), "bundesliga", page, rest.iter().map(|r| r.to_string()).collect()));
            }
        }
        assert_eq!(path(1, "bundesliga", "match", &["dortmund-bremen"]), format!("{BASE}de/bundesliga/spiele/dortmund-bremen/"));
        assert_eq!(read(BASE), Place { page: "home".into(), ..Place::default() });
        assert_eq!(read(&path(2, "", "home", &[])), Place { lang: Some(2), page: "home".into(), ..Place::default() });
        assert_eq!(read(&format!("{BASE}de/serie-a/nonsense/")).page, "missing");
    }
}
