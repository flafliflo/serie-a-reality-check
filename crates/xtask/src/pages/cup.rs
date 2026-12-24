//! The pages of the Champions League as text, for search engines and readers without the app.
use super::{Page, crumbs, first, decimal, escape, link, list, percent, signed};
use model::address::{ORIGIN, path};
use model::cup::{Club, Cup, Game, ID, NAME, PHASE};
use model::text;
use serde_json::json;

fn name(cup: &Cup, id: &str, lang: usize) -> String {
    cup.club(id).map_or("", |c| text::club(&c.id, &c.name, lang)).into()
}

fn club(c: &Club, lang: usize) -> String {
    link(&path(lang, ID, "team", &[&c.slug]), text::club(&c.id, &c.name, lang))
}

fn game(cup: &Cup, g: &Game, lang: usize) -> String {
    let pair = format!("{} \u{2013} {}", name(cup, &g.home, lang), name(cup, &g.away, lang));
    let rest = match (g.score, g.chance) {
        (Some((x, y)), _) => format!(" {x}:{y}"),
        (None, Some([h, d, a])) => format!(": {} / {} / {}", percent(h), percent(d), percent(a)),
        _ => String::new(),
    };
    format!("{}, {}{}", text::day(&g.date, lang), link(&path(lang, ID, "match", &[&g.slug]), &pair), escape(&rest))
}

/// The heading and the latest facts, for the front page.
pub fn news(cup: &Cup, lang: usize) -> String {
    format!("<h2>{}</h2>\n{}", link(&path(lang, ID, "home", &[]), NAME), facts(cup, lang))
}

fn facts(cup: &Cup, lang: usize) -> String {
    let (lead, best) = (&cup.clubs[0], cup.by_stage(5)[0]);
    let (k, leader, points, fav, chance) = (cup.matchday(), club(lead, lang), lead.points, club(best, lang), escape(&percent(best.now.title())));
    let mut rows = vec![
        say!(lang, "Leader after {k} matchdays: {leader}, {points} points", "An der Spitze nach {k} Spieltagen: {leader}, {points} Punkte", "In testa dopo {k} giornate: {leader}, {points} punti"),
        say!(lang, "Title favourite: {fav}, {chance}", "Titelfavorit: {fav}, {chance}", "Favorita per il titolo: {fav}, {chance}"),
    ];
    if let Some(c) = cup.surprise() {
        let (who, extra) = (club(c, lang), signed(c.now.points - c.before.points));
        rows.push(say!(lang, "Biggest surprise: {who}, {extra} points against the prediction", "Grösste Überraschung: {who}, {extra} Punkte zur Prognose", "La sorpresa: {who}, {extra} punti sulla previsione"));
    }
    list(rows)
}

pub fn all(cup: &Cup, lang: usize) -> Vec<Page> {
    let page = |page: &str, slug: &str, title: String, description: String, body: String| {
        let urls = [0, 1, 2].map(|l| path(l, ID, page, &[slug]));
        let (front, home) = (path(lang, "", "home", &[]), path(lang, ID, "home", &[]));
        let mut steps = vec![("Calciometro", front.as_str()), (NAME, home.as_str())];
        if page != "home" {
            steps.push((&title, &urls[lang]));
        }
        Page {
            data: vec![crumbs(&steps)],
            title: format!("{title} | {}Calciometro", if title.contains(NAME) { String::new() } else { format!("{NAME} | ") }),
            text: first::page(ID, lang, page, &["season", "matches", "forecast"], &if page == "home" { first::cup_top(cup, lang) } else { first::opening(page, &title, &description) }, &(body + &first::way(&steps[..2]))),
            league: ID.into(), lang, other: None, listed: true, club: None, updated: cup.updated.clone(), urls, description,
        }
    };
    let (season, k, day) = (cup.season.replace('-', "/"), cup.matchday(), cup.coming());
    let titles = cup.by_stage(5);
    let (fav, chance) = (name(cup, &titles[0].id, lang), percent(titles[0].now.title()));
    let words = [["Table", "Games", "Forecast", "Method and sources"], ["Tabelle", "Spiele", "Prognose", "Methode und Quellen"], ["Classifica", "Partite", "Previsione", "Metodo e fonti"]][lang];
    let menu = list(["season", "matches", "forecast", "method"].iter().zip(words).map(|(p, w)| link(&path(lang, ID, p, &[]), w)));
    let mut out = vec![
        page("home", "",
            say!(lang, "{NAME} {season}: who wins?", "{NAME} {season}: Wer gewinnt?", "{NAME} {season}: chi vince?"),
            say!(lang, "{fav} have the best chance of winning the {NAME}: {chance}. Table, games and chances of all 36 clubs, updated after every matchday.", "{fav} hat die besten Chancen, die {NAME} zu gewinnen: {chance}. Tabelle, Spiele und Chancen aller 36 Klubs, nach jedem Spieltag neu.", "{fav} ha le migliori probabilità di vincere la {NAME}: {chance}. Classifica, partite e probabilità di tutte le 36 squadre, aggiornate dopo ogni giornata."),
            facts(cup, lang) + &menu),
        page("season", "",
            say!(lang, "{NAME} {season}: the table", "{NAME} {season}: die Tabelle", "{NAME} {season}: la classifica"),
            say!(lang, "The table of the {NAME} after {k} matchdays, with every club\u{2019}s chance of the top 8 and the top 24.", "Die Tabelle der {NAME} nach {k} Spieltagen, mit den Chancen jedes Klubs auf Top 8 und Top 24.", "La classifica della {NAME} dopo {k} giornate, con le probabilità di ogni squadra di finire tra le prime 8 e le prime 24."),
            list(cup.clubs.iter().enumerate().map(|(i, c)| {
                let (n, who, points, direct) = (i + 1, club(c, lang), c.points, escape(&percent(c.now.direct)));
                say!(lang, "{n}. {who}, {points} points, top 8 {direct}", "{n}. {who}, {points} Punkte, Top 8 {direct}", "{n}. {who}, {points} punti, prime 8 {direct}")
            }))),
        page("matches", "",
            say!(lang, "{NAME}: games and chances", "{NAME}: Spiele und Chancen", "{NAME}: partite e probabilità"),
            say!(lang, "The next games of the {NAME} with the chances of both clubs, and all results.", "Die nächsten Spiele der {NAME} mit den Chancen beider Klubs und alle Resultate.", "Le prossime partite della {NAME} con le probabilità delle due squadre e tutti i risultati."),
            list(cup.games.iter().filter(|g| g.matchday >= day).chain(cup.games.iter().filter(|g| g.matchday < day)).map(|g| game(cup, g, lang)))),
        page("forecast", "",
            say!(lang, "{NAME} forecast: chances of every club", "{NAME}-Prognose: Chancen aller Klubs", "Previsione {NAME}: le probabilità di ogni squadra"),
            say!(lang, "How likely each of the 36 clubs is to win the {NAME} or reach the final. Favourite: {fav}, {chance}.", "Wie wahrscheinlich jeder der 36 Klubs die {NAME} gewinnt oder den Final erreicht. Favorit: {fav}, {chance}.", "Quanto è probabile che ognuna delle 36 squadre vinca la {NAME} o arrivi in finale. Favorita: {fav}, {chance}."),
            list(titles.iter().map(|c| {
                let (who, title, last) = (club(c, lang), escape(&percent(c.now.title())), escape(&percent(c.now.stages[4])));
                say!(lang, "{who}: title {title}, final {last}", "{who}: Titel {title}, Final {last}", "{who}: titolo {title}, finale {last}")
            }))),
        page("method", "",
            say!(lang, "Method and sources of the {NAME} forecast", "Methode und Quellen der {NAME}-Prognose", "Metodo e fonti della previsione {NAME}"),
            say!(lang, "How the {NAME} forecast is made, how accurate it is and where the data comes from.", "Wie die Prognose der {NAME} entsteht, wie genau sie ist und woher die Daten stammen.", "Come nasce la previsione della {NAME}, quanto è precisa e da dove vengono i dati."),
            menu.clone()),
    ];
    for (i, c) in cup.clubs.iter().enumerate() {
        let (who, n, points, title, last16) = (name(cup, &c.id, lang), i + 1, c.points, percent(c.now.title()), percent(c.now.stages[1]));
        let expected = decimal(c.before.points, lang);
        let mut p = page("team", &c.slug,
            say!(lang, "{who} in the {NAME}", "{who} in der {NAME}", "{who} in {NAME}"),
            say!(lang, "{who}: place {n} with {points} points. Chance of the round of 16 {last16}, of the title {title}. {expected} points were expected before the start.", "{who}: Platz {n} mit {points} Punkten. Chance auf das Achtelfinal {last16}, auf den Titel {title}. Vor dem Start erwartet: {expected} Punkte.", "{who}: {n}º posto con {points} punti. Probabilità degli ottavi {last16}, del titolo {title}. Punti previsti prima del via: {expected}."),
            list(cup.games.iter().filter(|g| g.home == c.id || g.away == c.id).map(|g| game(cup, g, lang))));
        p.club = Some(c.id.clone());
        p.data.push(json!({"@context": "https://schema.org", "@type": "SportsTeam", "name": who, "sport": "Soccer", "url": format!("{ORIGIN}{}", p.urls[lang])}));
        out.push(p);
    }
    for g in &cup.games {
        let (home, away, day, year, k) = (name(cup, &g.home, lang), name(cup, &g.away, lang), text::day(&g.date, lang), g.date.get(..4).unwrap_or_default(), g.matchday);
        let when = if k <= PHASE { say!(lang, "matchday {k}", "{k}. Spieltag", "{k}ª giornata") } else { say!(lang, "knock-out round", "K.-o.-Runde", "fase a eliminazione") };
        let (title, description) = match (g.score, g.chance) {
            (Some((x, y)), _) => (format!("{home} \u{2013} {away} {x}:{y}"), format!("{NAME}, {when}, {day} {year}: {home} {x}, {away} {y}.")),
            (None, Some([h, d, a])) => {
                let (h, d, a) = (percent(h), percent(d), percent(a));
                (say!(lang, "{home} \u{2013} {away}: forecast", "{home} \u{2013} {away}: Prognose", "{home} \u{2013} {away}: pronostico"),
                    say!(lang, "{NAME}, {when}, {day} {year}: {home} win {h}, draw {d}, {away} win {a}.", "{NAME}, {when}, {day} {year}: Sieg {home} {h}, Remis {d}, Sieg {away} {a}.", "{NAME}, {when}, {day} {year}: vittoria {home} {h}, pari {d}, vittoria {away} {a}."))
            }
            _ => (format!("{home} \u{2013} {away}"), format!("{NAME}, {when}, {day} {year}.")),
        };
        let mut p = page("match", &g.slug, title, description, list(g.goals.iter().map(|x| format!("{}\u{2032} {} ({})", escape(&x.minute), escape(&x.player), if x.home { &home } else { &away }))));
        let team = |name: &str| json!({"@type": "SportsTeam", "name": name});
        p.data.push(json!({"@context": "https://schema.org", "@type": "SportsEvent", "name": format!("{home} \u{2013} {away}"), "sport": "Soccer", "startDate": g.date, "url": format!("{ORIGIN}{}", p.urls[lang]), "homeTeam": team(&home), "awayTeam": team(&away), "superEvent": {"@type": "SportsEvent", "name": format!("{NAME} {season}")}}));
        out.push(p);
    }
    out
}
