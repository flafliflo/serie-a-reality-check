//! Words that the website and the builder of its pages both need. Languages in the order of `address::LANGUAGES`.

/// Clubs with a name of their own in English or Italian. German uses the name from the data.
const CLUBS: [(&str, &str, &str); 23] = [
    ("FCB", "Bayern Munich", "Bayern Monaco"),
    ("RBL", "Leipzig", "Lipsia"),
    ("SGE", "Frankfurt", "Francoforte"),
    ("VFB", "Stuttgart", "Stoccarda"),
    ("SCF", "Freiburg", "Friburgo"),
    ("M05", "Mainz", "Magonza"),
    ("FCA", "Augsburg", "Augusta"),
    ("SVW", "Bremen", "Brema"),
    ("FCU", "Union Berlin", "Union Berlino"),
    ("KOE", "Cologne", "Colonia"),
    ("HSV", "Hamburg", "Amburgo"),
    ("AEK", "AEK Athens", "AEK Atene"),
    ("ATM", "Atlético Madrid", "Atletico Madrid"),
    ("BAR", "Barcelona", "Barcellona"),
    ("BET", "Real Betis", "Betis"),
    ("BRU", "Club Brugge", "Bruges"),
    ("LIL", "Lille", "Lilla"),
    ("PSG", "Paris Saint-Germain", "Paris Saint-Germain"),
    ("SHA", "Shakhtar Donetsk", "Shakhtar Donetsk"),
    ("SLP", "Slavia Prague", "Slavia Praga"),
    ("SPO", "Sporting", "Sporting"),
    ("PSV", "PSV Eindhoven", "PSV"),
    ("BOD", "Bodø/Glimt", "Bodø/Glimt"),
];

/// The name of a club as fans of this language know it.
pub fn club<'a>(id: &str, name: &'a str, lang: usize) -> &'a str {
    match (CLUBS.iter().find(|c| c.0 == id), lang) {
        (Some(c), 0) => c.1,
        (Some(c), 2) => c.2,
        _ => name,
    }
}

/// Italian needs an article before a club: il Milan, la Lazio, l'Inter, lo Schalke.
pub fn article(id: &str, name: &str) -> &'static str {
    let mut letters = name.chars();
    let (first, second) = (letters.next().unwrap_or(' '), letters.next().unwrap_or(' '));
    match first {
        'A' | 'E' | 'I' | 'O' | 'U' | 'H' => "l\u{2019}",
        'S' if !"aeiou".contains(second) => "lo ",
        _ if ["FIO", "JUV", "LAZ", "ROM"].contains(&id) => "la ",
        _ => "il ",
    }
}

const MONTHS: [[&str; 12]; 3] = [
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
    ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
    ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"],
];

/// "2027-01-02" becomes "2 January", "2. Januar" or "2 gennaio".
pub fn day(iso: &str, lang: usize) -> String {
    let part = |r: std::ops::Range<usize>| iso.get(r).and_then(|s| s.parse::<usize>().ok()).unwrap_or(1);
    let month = MONTHS[lang][part(5..7).clamp(1, 12) - 1];
    format!("{}{} {month}", part(8..10), if lang == 1 { "." } else { "" })
}

/// The drawing on a tab, in the lines of a 24 by 24 grid.
pub fn icon(id: &str) -> &'static str {
    match id {
        "season" => "M4 6h16M4 12h11M4 18h7",
        "matches" => "M4 6.500h16v13H4zM4 10.500h16M8.500 4v4M15.500 4v4",
        "forecast" => "M4 17l5-5 4 3 7-8M15.500 7H20v4.500",
        "players" => "M12 11.500a3.750 3.750 0 1 0 0-7.500 3.750 3.750 0 0 0 0 7.500zM4.500 20c.6-3.700 3.600-5.500 7.500-5.500s6.900 1.800 7.500 5.500",
        _ => "M5.500 12h.01M12 12h.01M18.500 12h.01",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clubs_have_their_italian_article() {
        for (id, name, with) in [("VFB", "Stuttgart", "lo Stoccarda"), ("S04", "Schalke", "lo Schalke"), ("TSG", "Hoffenheim", "l\u{2019}Hoffenheim"), ("HSV", "Hamburg", "l\u{2019}Amburgo"),
            ("SUN", "Sunderland", "il Sunderland"), ("SAS", "Sassuolo", "il Sassuolo"), ("ROM", "Roma", "la Roma"), ("INT", "Inter", "l\u{2019}Inter"), ("FCB", "Bayern München", "il Bayern Monaco")] {
            let name = club(id, name, 2);
            assert_eq!(format!("{}{name}", article(id, name)), with);
        }
        assert_eq!((club("KOE", "Köln", 0), club("KOE", "Köln", 1)), ("Cologne", "Köln"));
    }

    #[test]
    fn days_are_written_out() {
        assert_eq!([0, 1, 2].map(|l| day("2027-01-02", l)), ["2 January", "2. Januar", "2 gennaio"]);
    }
}
