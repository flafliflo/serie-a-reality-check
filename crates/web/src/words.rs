//! Wording shared by several pages.
use crate::analysis::{Impact, Metric};
use crate::fmt::{num, percent, plural};
use crate::i18n::{Lang, lang, pick};
use crate::t;
use model::site::{Currency, SitePlayer, Transfer, TransferKind};

/// Italian Wikipedia uses Italian city names: Italian, English, German.
const CITIES: [(&str, &str, &str); 34] = [
    ("Bayern Monaco", "Bayern Munich", "Bayern München"), ("Lipsia", "Leipzig", "Leipzig"), ("Strasburgo", "Strasbourg", "Strassburg"), ("Siviglia", "Sevilla", "Sevilla"),
    ("Marsiglia", "Marseille", "Marseille"), ("Lione", "Lyon", "Lyon"), ("Nizza", "Nice", "Nizza"), ("Francoforte", "Frankfurt", "Frankfurt"), ("Stoccarda", "Stuttgart", "Stuttgart"),
    ("Friburgo", "Freiburg", "Freiburg"), ("Magonza", "Mainz", "Mainz"), ("Colonia", "Cologne", "Köln"), ("Amburgo", "Hamburg", "Hamburg"), ("Brema", "Bremen", "Bremen"),
    ("Augusta", "Augsburg", "Augsburg"), ("Berlino", "Berlin", "Berlin"), ("Salisburgo", "Salzburg", "Salzburg"), ("Basilea", "Basel", "Basel"), ("Zurigo", "Zurich", "Zürich"),
    ("Lucerna", "Lucerne", "Luzern"), ("San Gallo", "St. Gallen", "St. Gallen"), ("Losanna", "Lausanne", "Lausanne"), ("Ginevra", "Geneva", "Genf"), ("Lilla", "Lille", "Lille"),
    ("Tolosa", "Toulouse", "Toulouse"), ("Maiorca", "Mallorca", "Mallorca"), ("Barcellona", "Barcelona", "Barcelona"), ("Lisbona", "Lisbon", "Lissabon"), ("Anversa", "Antwerp", "Antwerpen"),
    ("Copenaghen", "Copenhagen", "Kopenhagen"), ("Zagabria", "Zagreb", "Zagreb"), ("Mosca", "Moscow", "Moskau"), ("Belgrado", "Belgrade", "Belgrad"), ("Praga", "Prague", "Prag"),
];

/// Replaces whole words only, so club names stay intact.
fn swap(name: &str, from: &str, to: &str) -> Option<String> {
    let i = name.find(from)?;
    let (before, after) = (&name[..i], &name[i + from.len()..]);
    let edge = |c: Option<char>| !c.is_some_and(char::is_alphabetic);
    (edge(before.chars().next_back()) && edge(after.chars().next())).then(|| format!("{before}{to}{after}"))
}

/// English article labels are matched as complete club names, including reserve sides.
fn english_club_name(name: &str, language: Lang) -> String {
    const CLUBS: &[(&str, &str, &str)] = &[
        ("Bayern Munich", "Bayern München", "Bayern Monaco"), ("Inter Milan", "Inter", "Inter"), ("AC Milan", "Milan", "Milan"),
        ("Red Star Belgrade", "Roter Stern Belgrad", "Stella Rossa"), ("Slavia Prague", "Slavia Prag", "Slavia Praga"),
        ("Sparta Prague", "Sparta Prag", "Sparta Praga"), ("Copenhagen", "Kopenhagen", "Copenaghen"), ("Club Brugge", "Brügge", "Bruges"),
        ("Strasbourg", "Strassburg", "Strasburgo"), ("Red Bull Salzburg", "Salzburg", "Salisburgo"), ("Lille", "Lille", "Lilla"),
        ("Marseille", "Marseille", "Marsiglia"), ("Lyon", "Lyon", "Lione"), ("Nice", "Nizza", "Nizza"), ("Sevilla", "Sevilla", "Siviglia"),
        ("Basel", "Basel", "Basilea"), ("Zürich", "Zürich", "Zurigo"), ("Sporting CP", "Sporting Lissabon", "Sporting Lisbona"),
        ("Dynamo Kyiv", "Dynamo Kiew", "Dinamo Kiev"),
    ];
    let base = name.strip_suffix(" II").unwrap_or(name);
    match CLUBS.iter().find(|c| c.0 == base) {
        Some(&(en, de, it)) => format!("{}{}", match language { Lang::En => en, Lang::De => de, Lang::It => it }, &name[base.len()..]),
        None => name.into(),
    }
}

pub fn club_name(name: Option<&str>) -> String {
    let Some(name) = name else {
        // The Italian articles leave the club out for players without a contract.
        return if crate::data::rules().id == "serie-a" { t!("No club", "Vereinslos", "Svincolato") } else { t!("Club unspecified", "Klub nicht angegeben", "Club non indicato") };
    };
    if crate::data::rules().id != "serie-a" { return english_club_name(name, lang()); }
    if lang() == Lang::It {
        return name.into();
    }
    CITIES.iter().fold(name.to_string(), |s, (it, en, de)| swap(&s, it, pick(en, de, it)).unwrap_or(s))
}

pub fn position(p: Option<&str>) -> &'static str {
    match p {
        Some("FW") => pick("Forward", "Sturm", "Attaccante"),
        Some("MF") => pick("Midfield", "Mittelfeld", "Centrocampista"),
        Some("DF") => pick("Defence", "Abwehr", "Difensore"),
        Some("GK") => pick("Goalkeeper", "Tor", "Portiere"),
        _ => pick("Position unknown", "Position unbekannt", "Ruolo non indicato"),
    }
}

fn kind(k: TransferKind) -> &'static str {
    use TransferKind::*;
    match k {
        Promoted => pick("Promoted to the first team", "In die erste Mannschaft aufgerückt", "Promosso in prima squadra"),
        Demoted => pick("Moved to the reserves", "In die zweite Mannschaft versetzt", "Passato alla seconda squadra"),
        Permanent => pick("Permanent", "Fester Transfer", "A titolo definitivo"),
        Bought => pick("Bought after a loan", "Nach Leihe gekauft", "Riscattato"),
        LoanEnd => pick("End of loan", "Leihende", "Fine prestito"),
        Loan => pick("Loan", "Leihe", "Prestito"),
        LoanOption => pick("Loan with option", "Leihe mit Kaufoption", "Prestito con diritto"),
        LoanObligation => pick("Loan, then a purchase", "Leihe mit Kaufpflicht", "Prestito con obbligo"),
        Free => pick("Free transfer", "Ablösefrei", "A parametro zero"),
        Released => pick("Released", "Vertrag aufgelöst", "Risoluzione"),
        Other => pick("Other", "Anderes", "Altro"),
    }
}

pub fn millions(n: f64, currency: Currency) -> String {
    if n == 0. {
        return t!("Free", "Gratis", "Gratis");
    }
    let s = num(n, usize::from(n.fract() != 0.));
    let sign = currency.sign();
    t!("{sign}{s}m", "{s} Mio. {sign}", "{s} mln {sign}")
}

/// The type of deal. For a loan, the sum is what a later purchase would cost.
pub fn deal(m: &Transfer) -> String {
    let k = kind(m.kind);
    let later = crate::data::rules().id == "serie-a" && matches!(m.kind, TransferKind::Loan | TransferKind::LoanOption | TransferKind::LoanObligation);
    match m.fee {
        None => k.into(),
        Some(f) if later && f > 0. => format!("{k}, {} {}", pick("later", "später", "poi"), millions(f, m.currency)),
        // A sum says by itself that the player was bought.
        Some(f) if f > 0. && matches!(m.kind, TransferKind::Permanent) => millions(f, m.currency),
        Some(f) => format!("{k}, {}", millions(f, m.currency)),
    }
}

/// A sum already due, as opposed to a possible later purchase.
pub fn paid(m: &Transfer) -> Option<f64> {
    matches!(m.kind, TransferKind::Permanent | TransferKind::Bought).then_some(m.fee).flatten()
}

pub fn impact(i: Impact) -> &'static str {
    match i {
        Impact::Hit => pick("Beating the prediction", "Schlägt ein", "Sopra le attese"),
        Impact::Regular => pick("Regular", "Stammkraft", "Titolare"),
        Impact::Rotation => pick("Rotation", "Rotation", "Turnover"),
        Impact::Fringe => pick("Hardly plays", "Spielt kaum", "Gioca poco"),
        Impact::Behind => pick("Behind the prediction", "Unter den Erwartungen", "Sotto le attese"),
    }
}

pub fn metric(m: Metric) -> &'static str {
    use Metric::*;
    match m {
        Scored => pick("Goals per game", "Tore pro Spiel", "Gol a partita"),
        Conceded => pick("Conceded per game", "Gegentore pro Spiel", "Gol subiti a partita"),
        Late => pick("Conceded late, after minute 75", "Späte Gegentore ab der 76. Minute", "Gol subiti dopo il 75º"),
        Early => pick("Conceded early, first 30 minutes", "Frühe Gegentore in den ersten 30 Minuten", "Gol subiti nei primi 30 minuti"),
        Dropped => pick("Points lost after leading", "Nach Führung verspielte Punkte", "Punti persi dopo il vantaggio"),
        Behind => pick("Points won after conceding first", "Punkte nach Rückstand", "Punti dopo lo svantaggio"),
        Star => pick("Goals from one player", "Tore von einem einzigen Spieler", "Gol da un solo giocatore"),
        HomePoints => pick("Points at home", "Punkte zu Hause", "Punti in casa"),
        AwayPoints => pick("Points away", "Punkte auswärts", "Punti in trasferta"),
        Support => pick("Goals from midfield and defence", "Tore aus Mittelfeld und Abwehr", "Gol da centrocampo e difesa"),
    }
}

pub fn metric_value(m: Metric, v: f64) -> String {
    if m == Metric::Star { percent(v) } else { num(v, 2) }
}

/// What a club could try. General coaching ideas tied to the measure, not inside knowledge.
pub fn advice(m: Metric, star: &str) -> String {
    use Metric::*;
    match m {
        Scored => t!("Commit one more player to attacks and look for a proven scorer.", "Mit einem Mann mehr angreifen und einen echten Torjäger holen.", "Portare un uomo in più in attacco e cercare un bomber affidabile."),
        Conceded => t!("Keep the lines closer together and protect the area in front of the defence.", "Enger zusammenstehen und den Raum vor der Abwehr besser schützen.", "Tenere le linee più strette e proteggere lo spazio davanti alla difesa."),
        Late => t!("Bring on fresh legs before minute 70 and defend further from the own goal.", "Vor der 70. Minute frische Kräfte bringen und weiter weg vom eigenen Tor verteidigen.", "Inserire forze fresche prima del 70º e difendere più lontano dalla porta."),
        Early => t!("Start with less risk: secure passing first, press later.", "Mit weniger Risiko beginnen: erst sicher passen, später pressen.", "Iniziare con meno rischi: prima il possesso sicuro, poi il pressing."),
        Dropped => t!("When ahead, keep the ball longer instead of dropping back.", "Nach einer Führung den Ball länger halten, statt sich zurückzuziehen.", "In vantaggio, tenere di più il pallone invece di abbassarsi."),
        Behind => t!("Prepare a second plan with an extra attacker for when they fall behind.", "Für Rückstände einen Plan B mit einem Stürmer mehr üben.", "Preparare un piano B con un attaccante in più in caso di svantaggio."),
        Star => t!("Find a second source of goals, so that a quiet day for {star} is not decisive.", "Einen zweiten Torschützen finden, falls {star} mal nicht trifft.", "Trovare una seconda fonte di gol, così una giornata storta di {star} non decide tutto."),
        HomePoints => t!("Take more initiative at home against teams that defend deep.", "Zu Hause mehr Initiative zeigen, wenn der Gegner tief verteidigt.", "In casa prendere più iniziativa contro chi si chiude."),
        AwayPoints => t!("Play away games more compactly and look for quick counter-attacks.", "Auswärts kompakter spielen und auf schnelle Konter setzen.", "In trasferta giocare più compatti e puntare sul contropiede."),
        Support => t!("Let midfielders arrive in the box more often and practise set pieces.", "Mittelfeldspieler öfter in den Strafraum nachrücken lassen und Standards üben.", "Far inserire di più i centrocampisti in area e lavorare sui calci piazzati."),
    }
}

/// Positions that would help with a weak spot.
pub fn roles_for(m: Metric) -> &'static [&'static str] {
    match m {
        Metric::Scored | Metric::Star => &["FW"],
        Metric::Support => &["MF", "DF"],
        _ => &[],
    }
}

pub fn age(born: &str) -> Option<u32> {
    let mut parts = born.split('-').map(|x| x.parse::<u32>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    let now = js_sys::Date::new_0();
    let before = (now.get_month() + 1, now.get_date()) < (m, d);
    now.get_full_year().checked_sub(y + u32::from(before))
}

/// Surname, or everything after the first word.
pub fn short_name(p: &SitePlayer) -> &str {
    p.name.split_once(' ').map_or(&p.name, |x| x.1)
}

/// Empty where the source does not say.
pub fn conceded(p: &SitePlayer) -> String {
    let Some(n) = p.conceded else { return String::new() };
    plural(n as usize, pick("conceded", "Gegentor", "subito"), pick("conceded", "Gegentore", "subiti"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_clubs_match_whole_names_and_reserve_sides() {
        assert_eq!(english_club_name("Bayern Munich II", Lang::De), "Bayern München II");
        assert_eq!(english_club_name("Bayern Munich II", Lang::It), "Bayern Monaco II");
        assert_eq!(english_club_name("Red Star Belgrade", Lang::En), "Red Star Belgrade");
        assert_eq!(english_club_name("Red Star Belgrade", Lang::It), "Stella Rossa");
        assert_eq!(english_club_name("Sporting CP", Lang::De), "Sporting Lissabon");
        assert_eq!(english_club_name("FC Copenhagen", Lang::It), "FC Copenhagen");
    }

    #[test]
    fn cities_change_only_as_whole_words() {
        assert_eq!(swap("Olympique Lione", "Lione", "Lyon").as_deref(), Some("Olympique Lyon"));
        assert_eq!(swap("Lionel", "Lione", "Lyon"), None);
        assert_eq!(swap("Colonia", "Colonia", "Köln").as_deref(), Some("Köln"));
    }
}
