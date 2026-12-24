//! Words that the website and the builder of its pages both need. Languages in the order of `address::LANGUAGES`.

/// Clubs with a name of their own in English or Italian. German uses the name from the data.
const CLUBS: [(&str, &str, &str); 25] = [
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
    ("SEV", "Sevilla", "Siviglia"),
    ("DEP", "Deportivo La Coruña", "Deportivo La Coruña"),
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
        _ if ["FIO", "JUV", "LAZ", "ROM", "RSO"].contains(&id) => "la ",
        _ => "il ",
    }
}

/// "La Liga" already has an article, which a sentence written for any league would double.
pub fn one_article(text: String) -> String {
    const TWICE: [(&str, &str); 11] = [
        ("The La Liga", "La Liga"), ("the La Liga", "La Liga"),
        ("Die La Liga", "La Liga"), ("der La Liga", "der spanischen Liga"), ("zur La Liga", "zur spanischen Liga"),
        ("La La Liga", "La Liga"), ("la La Liga", "la Liga"), ("della La Liga", "della Liga"), ("alla La Liga", "alla Liga"),
        ("in La Liga", "nella Liga"), ("di La Liga", "della Liga"),
    ];
    if !text.contains(" La Liga") { return text }
    // The longer Italian words end like the shorter ones, so whole words are compared.
    let at_word = |t: &str, i: usize| !t[..i].chars().next_back().is_some_and(char::is_alphabetic);
    TWICE.iter().fold(text, |mut t, (from, to)| {
        while let Some(i) = t.match_indices(from).map(|m| m.0).find(|i| at_word(&t, *i) && !t[i + from.len()..].starts_with('-')) { t.replace_range(i..i + from.len(), to) }
        t
    })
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
    fn la_liga_has_one_article() {
        for (from, to) in [("The La Liga against", "La Liga against"), ("Die La Liga gegen", "La Liga gegen"), ("Spieler der La Liga im", "Spieler der spanischen Liga im"),
            ("La La Liga contro", "La Liga contro"), ("vincere la La Liga: 9%", "vincere la Liga: 9%"), ("giocatori della La Liga", "giocatori della Liga"), ("legato alla La Liga", "legato alla Liga"),
            ("Bar\u{e7}a in La Liga", "Bar\u{e7}a nella Liga"), ("Tore in der Serie A", "Tore in der Serie A"), ("Mercato La Liga", "Mercato La Liga"), ("Quellen der La Liga-Prognose", "Quellen der La Liga-Prognose")] {
            assert_eq!(one_article(from.into()), to);
        }
    }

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
