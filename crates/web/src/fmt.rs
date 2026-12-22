//! Numbers, places and dates in the visitor's language.
use crate::i18n::{Lang, lang, pick};
use crate::t;

fn grouped(whole: &str, sep: char) -> String {
    let n = whole.len();
    whole.chars().enumerate().flat_map(|(i, c)| (i > 0 && (n - i) % 3 == 0).then_some(sep).into_iter().chain([c])).collect()
}

pub fn num(n: f64, digits: usize) -> String {
    let (dot, sep) = match lang() { Lang::En => ('.', ','), Lang::De => (',', '\u{2019}'), Lang::It => (',', '.') };
    let s = format!("{:.digits$}", n.abs());
    let (whole, rest) = s.split_once('.').unwrap_or((&s, ""));
    let minus = if n < 0. && s.contains(|c: char| c.is_ascii_digit() && c != '0') { "\u{2212}" } else { "" };
    let whole = if whole.len() > 4 || (whole.len() == 4 && lang() == Lang::En) { grouped(whole, sep) } else { whole.into() };
    if rest.is_empty() { format!("{minus}{whole}") } else { format!("{minus}{whole}{dot}{rest}") }
}

pub fn percent(p: f64) -> String {
    if p < 0.005 {
        "<1%".into()
    } else if p > 0.995 {
        ">99%".into()
    } else {
        format!("{:.0}%", p * 100.)
    }
}

/// Always shows the direction, so it never depends on colour.
pub fn signed(n: f64, digits: usize) -> String {
    let s = num(n, digits);
    if n > 0. && s.contains(|c: char| c.is_ascii_digit() && c != '0') { format!("+{s}") } else { s }
}

pub fn tone(n: f64, neutral: f64) -> &'static str {
    if n.abs() < neutral { "even" } else if n > 0. { "above" } else { "below" }
}

/// A place in the table: 8th, 8., 8ª.
pub fn ordinal(n: usize) -> String {
    let tail = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    t!("{n}{tail}", "{n}.", "{n}ª")
}

/// Finishes "They are ...": top, auf Platz 1, in testa.
pub fn place(n: usize) -> String {
    if n == 1 { t!("top", "auf Platz 1", "in testa") } else { let o = ordinal(n); t!("{o}", "auf Platz {n}", "in {n}ª posizione") }
}

pub fn one_in(p: f64) -> String {
    if p <= 0. {
        return t!("less than 1 in 50,000", "weniger als 1 zu 50.000", "meno di 1 su 50.000");
    }
    let n = 1. / p;
    if n < 1.5 {
        return t!("very likely", "sehr wahrscheinlich", "molto probabile");
    }
    let r = if n < 20. { n.round() } else if n < 200. { (n / 5.).round() * 5. } else { (n / 100.).round() * 100. };
    let r = num(r, 0);
    t!("about 1 in {r}", "etwa 1 von {r}", "circa 1 su {r}")
}

pub fn day(iso: &str) -> String {
    let months = pick(
        ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
        ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
        ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"],
    );
    let part = |r: std::ops::Range<usize>| iso.get(r).and_then(|s| s.parse::<usize>().ok()).unwrap_or(1);
    let (d, m) = (part(8..10), months[(part(5..7) - 1).min(11)]);
    t!("{d} {m}", "{d}. {m}", "{d} {m}")
}

pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn matchday(k: usize) -> String {
    t!("Matchday {k}", "{k}. Spieltag", "{k}ª giornata")
}

/// Lower case without accents, for searching and sorting names.
pub fn fold(s: &str) -> String {
    let split = String::from(js_sys::JsString::from(s).normalize("NFD"));
    split.chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).flat_map(char::to_lowercase).map(|c| match c {
        'ø' => 'o',
        'ł' => 'l',
        'đ' => 'd',
        'ı' => 'i',
        c => c,
    }).collect()
}
