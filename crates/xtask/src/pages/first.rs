//! What a reader sees before the app runs. The bars, the first screens and the table are drawn like in the app, with
//! its classes, so that nothing moves when the app takes over: `main.rs`, `hero.rs`, `opening.rs`, `season.rs` and `cup.rs` in `web`.
use super::{League, escape, link, percent, signed};
use model::address::{BASE, LANGUAGES, path};
use model::cup::{self, Cup};
use model::glance::{by_performance, predicted, table};
use model::rules::LEAGUES;
use model::text;

/// The word of a page in the menu.
fn word(cup: bool, page: &str, lang: usize) -> &'static str {
    let words = match page {
        "season" if cup => ["Table", "Tabelle", "Classifica"], "season" => ["Season", "Saison", "Stagione"], "matches" => ["Games", "Spiele", "Partite"],
        "forecast" => ["Forecast", "Prognose", "Previsione"], "players" => ["Players", "Spieler", "Giocatori"], "transfers" => ["Transfers", "Transfers", "Mercato"],
        _ => ["Moments", "Momente", "Momenti"],
    };
    words[lang]
}

/// Pages that begin with a dark picture under the menu.
fn dark(page: &str) -> bool {
    matches!(page, "home" | "matches" | "moments")
}

/// Competitions, menu and, on a phone, the tabs. `menu` holds the pages of the competition and is empty on the front page.
fn bars(league: &str, lang: usize, page: &str, menu: &[&str]) -> String {
    let (cup, over) = (league == cup::ID, dark(page));
    let current = |here: bool| if here { " aria-current=\"true\"" } else { "" };
    let rows: String = LEAGUES.into_iter().map(|r| (r.id, r.name)).chain(cup::SHOWN.then_some((cup::ID, cup::NAME))).map(|(id, name)| {
        format!("<a href=\"{}\"{}>{name}</a>", path(lang, id, "home", &[]), current(id == league))
    }).collect();
    let tab = match page { "team" => "season", "match" => "matches", "player" => "players", p => p };
    let links = |list: &[&str], drawn: bool| -> String {
        list.iter().map(|p| {
            let icon = if drawn { format!("<svg viewBox=\"0 0 24 24\" aria-hidden=\"true\"><path d=\"{}\"/></svg>", text::icon(p)) } else { String::new() };
            format!("<a href=\"{}\"{}>{icon}{}</a>", path(lang, league, p, &[]), current(*p == if drawn { tab } else { page }), word(cup, p, lang))
        }).collect()
    };
    let (competitions, main) = (["Competitions", "Wettbewerbe", "Competizioni"][lang], ["Main", "Hauptmenü", "Menu principale"][lang]);
    let nav = if menu.is_empty() { String::new() } else { format!("<nav id=\"menu\" aria-label=\"{main}\">{}</nav>", links(menu, false)) };
    let tabs = if menu.is_empty() { String::new() } else {
        let more = if cup { String::new() } else { format!("<span><svg viewBox=\"0 0 24 24\" aria-hidden=\"true\"><path d=\"{}\" stroke-width=\"3.200\"/></svg>{}</span>", text::icon("more"), ["More", "Mehr", "Altro"][lang]) };
        format!("<nav class=\"tabbar{}\" aria-label=\"{main}\">{}{more}</nav>\n", if over { " over" } else { "" }, links(&menu[..menu.len().min(4)], true))
    };
    format!("<nav class=\"leagues{}\" aria-label=\"{competitions}\"><div class=\"wrap\">{rows}</div></nav>\n<header class=\"site{}\"><div class=\"wrap\"><a class=\"brand\" href=\"{}\"><img src=\"./favicon.svg\" alt=\"\" width=\"26\" height=\"26\">Calciometro</a>{nav}<span class=\"theme\"><svg viewBox=\"0 0 20 20\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.700\" stroke-linecap=\"round\" aria-hidden=\"true\"><circle cx=\"8.500\" cy=\"8.500\" r=\"5.500\"/><path d=\"M12.700 12.700 17 17\"/></svg></span><span class=\"lang\">{}</span><span class=\"theme\"><svg viewBox=\"0 0 20 20\" aria-hidden=\"true\"><circle cx=\"10\" cy=\"10\" r=\"7\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.500\"/><path d=\"M10 3a7 7 0 0 1 0 14z\" fill=\"currentColor\"/></svg></span></div></header>\n{tabs}",
        if over { " dark" } else { "" }, if over { " over" } else { "" }, path(lang, "", "home", &[]), ["English", "Deutsch", "Italiano"][lang])
}

/// A whole page: the bars, the first screen, then the lists.
pub fn page(league: &str, lang: usize, page: &str, menu: &[&str], first: &str, body: &str) -> String {
    format!("{}{first}\n<div class=\"wrap narrow prose\">\n{body}</div>", bars(league, lang, page, menu))
}

/// The page for unknown addresses. The builder cannot know who comes, so it speaks all languages.
pub fn missing() -> String {
    let words = [("There is nothing here.", "The address may be old or mistyped.", "Go to the start page"), ("Hier gibt es nichts.", "Die Adresse ist vielleicht alt oder falsch geschrieben.", "Zur Startseite"), ("Qui non c\u{2019}è nulla.", "L\u{2019}indirizzo potrebbe essere vecchio o errato.", "Vai alla pagina iniziale")];
    words.iter().enumerate().map(|(l, (heading, lead, go))| {
        let tag = if l == 0 { "h1" } else { "h2" };
        format!("<header class=\"wrap opening\" lang=\"{}\"><{tag}>{heading}</{tag}><p class=\"lead\">{lead}</p><p><a class=\"more\" href=\"{}\">{go}</a></p></header>\n", LANGUAGES[l], path(l, "", "home", &[]))
    }).collect()
}

/// Heading and first sentence of an inner page.
pub fn opening(page: &str, heading: &str, lead: &str) -> String {
    let inner = format!("<header class=\"wrap opening\"><h1>{}</h1><p class=\"lead\">{}</p></header>", escape(heading), escape(lead));
    if dark(page) { format!("<div class=\"dark under\">{inner}</div>") } else { inner }
}

fn crest(id: &str, large: bool) -> String {
    format!("<span class=\"crest\" aria-hidden=\"true\"><img src=\"./crests/{id}{}.webp\" alt=\"\" decoding=\"async\"></span>", if large { "" } else { "-s" })
}

/// The first screen of a competition: the clubs in the order of the prediction.
pub fn hero(l: &League, lang: usize) -> String {
    let league = l.rules.name;
    let heading = ["Who is beating the prediction?", "Wer ist besser als die Prognose?", "Chi sta battendo la previsione?"][lang];
    let what = say!(lang, "The {league} against a forecast that knows nothing of this season. After every matchday you see which clubs and players are beating expectations.", "Die {league} gegen eine Prognose, die von dieser Saison nichts weiss. Nach jedem Spieltag siehst du, welche Klubs und Spieler die Erwartung schlagen.", "La {league} contro una previsione che non sa nulla di questa stagione. Dopo ogni giornata vedi quali club e giocatori superano le attese.");
    let before = ["The prediction before the season", "Die Prognose vor der Saison", "La previsione prima della stagione"][lang];
    let (see, end) = (["See the season", "Saison ansehen", "Guarda la stagione"][lang], ["How it will end", "Wie sie ausgeht", "Come finirà"][lang]);
    let clubs = predicted(&l.site);
    let spot = |p: usize| format!("--p:{p};--col:{};--row:{}", p % 10, p / 10);
    let crests: String = clubs.iter().enumerate().map(|(p, id)| format!("<li style=\"{}\">{}</li>", spot(p), crest(id, false))).collect();
    let places: String = (0..clubs.len()).map(|p| format!("<li class=\"n\" style=\"{}\">{}</li>", spot(p), p + 1)).collect();
    format!("<section class=\"hero telling\"><div class=\"intro dark\"><h1>{heading}</h1><p class=\"what\">{what}</p><div class=\"order\" aria-hidden=\"true\"><p><span class=\"on\">{before}</span></p><ol style=\"--clubs:{}\">{crests}{places}</ol></div><p class=\"go\"><a class=\"pill\" href=\"{}\">{see}</a><a class=\"more\" href=\"{}\">{end}</a></p></div></section>",
        clubs.len(), path(lang, l.rules.id, "season", &[]), path(lang, l.rules.id, "forecast", &[]))
}

/// The first screen of the Champions League: the three favourites.
pub fn cup_top(c: &Cup, lang: usize) -> String {
    let heading = ["Who wins the Champions League?", "Wer gewinnt die Champions League?", "Chi vince la Champions League?"][lang];
    let (n, k) = (c.draws, c.matchday());
    let n = format!("{}{}{:03}", n / 1000, [",", "\u{2019}", "."][lang], n % 1000);
    let lead = say!(lang, "Played {n} times, with every result up to matchday {k}.", "{n} Mal durchgespielt, mit allen Resultaten bis zum {k}. Spieltag.", "Simulata {n} volte, con tutti i risultati fino alla {k}ª giornata.");
    let first: String = c.by_stage(5).into_iter().take(3).map(|x| {
        format!("<li><a href=\"{}\">{}<strong>{}</strong><span>{}</span></a></li>", path(lang, cup::ID, "team", &[&x.slug]), crest(&x.id, true), escape(&percent(x.now.title())), escape(text::club(&x.id, &x.name, lang)))
    }).collect();
    let (all, see) = (["All chances", "Alle Chancen", "Tutte le probabilità"][lang], ["See the table", "Tabelle ansehen", "Guarda la classifica"][lang]);
    format!("<section class=\"cup-top dark\"><div class=\"wrap center\"><h1>{heading}</h1><p class=\"lead\">{lead}</p><ol class=\"podium\">{first}</ol><p class=\"ways\"><a class=\"pill\" href=\"{}\">{all}</a><a class=\"more\" href=\"{}\">{see}</a></p></div></section>",
        path(lang, cup::ID, "forecast", &[]), path(lang, cup::ID, "season", &[]))
}

/// The first screen of the front page. The pictures of the worlds appear only if the app takes a while.
pub fn worlds(lang: usize) -> String {
    let heading = ["Football, measured\u{a0}anew.", "Fussball, neu\u{a0}gemessen.", "Il calcio, con un altro\u{a0}metro."][lang];
    let what = ["Forecasts, tables and goals from Europe\u{2019}s big leagues.", "Prognosen, Tabellen und Tore aus Europas grossen Ligen.", "Previsioni, classifiche e gol dei grandi campionati europei."][lang];
    let list: String = LEAGUES.into_iter().map(|r| (r.id, r.name)).chain(cup::SHOWN.then_some((cup::ID, cup::NAME))).map(|(id, name)| {
        format!("<li><a href=\"{}\"><i class=\"orb\" style=\"--still:url('{BASE}balls/{id}-still.webp')\" aria-hidden=\"true\"></i><strong>{name}</strong></a></li>", path(lang, id, "home", &[]))
    }).collect();
    format!("<section class=\"journey dark static-balls\"><div class=\"world-stage\"><div class=\"tell first\"><h1>{heading}</h1><p>{what}</p></div><ul class=\"worlds\">{list}</ul></div></section>")
}

/// Heading, first sentence and table of the season page.
pub fn season(l: &League, lang: usize) -> String {
    let (site, k) = (&l.site, l.site.forecast.matchday);
    let name = |id: &str| escape(site.teams.iter().find(|t| t.id == id).map_or("", |t| text::club(id, &t.name, lang)));
    let rows = table(site, k);
    let best = by_performance(site)[0];
    let (club, then, now) = (name(best), site.forecast.performance[best].preseason_rank, rows.iter().position(|r| r.id == best).map_or(0, |i| i + 1));
    let lead = if now == 1 {
        say!(lang, "Expected before the season: {club} in place {then}. Now they are top.", "Vor der Saison erwartet: {club} auf Platz {then}. Jetzt steht der Klub auf Platz 1.", "Atteso prima del via: {club} al {then}º posto. Ora è in testa.")
    } else {
        say!(lang, "Expected before the season: {club} in place {then}. Now they are in place {now}.", "Vor der Saison erwartet: {club} auf Platz {then}. Jetzt steht der Klub auf Platz {now}.", "Atteso prima del via: {club} al {then}º posto. Ora è in {now}ª posizione.")
    };
    let heads: String = [
        ("", ["Pl", "Sp", "G"]), ("wide", ["W", "S", "V"]), ("wide", ["D", "U", "N"]), ("wide", ["L", "N", "P"]), ("wide", ["Goals", "Tore", "Gol"]), ("", ["GD", "TD", "DR"]), ("", ["Pts", "Pkt.", "Pt"]), ("", ["+/\u{2212}"; 3]),
    ].iter().map(|(class, words)| format!("<th scope=\"col\" class=\"num {class}\">{}</th>", words[lang])).collect();
    let lines: String = rows.iter().enumerate().map(|(i, r)| {
        let diff = site.forecast.performance[r.id].diff;
        let tone = if diff.abs() < 0.5 { "even" } else if diff > 0. { "above" } else { "below" };
        format!("<tr><td class=\"num soft\">{}</td><th scope=\"row\"><a class=\"club\" href=\"{}\">{}<span class=\"name\">{}</span></a></th><td class=\"num\">{}</td><td class=\"num wide\">{}</td><td class=\"num wide\">{}</td><td class=\"num wide\">{}</td><td class=\"num wide\">{}:{}</td><td class=\"num\">{}</td><td class=\"num strong\">{}</td><td class=\"num\"><span class=\"diff {tone}\">{}</span></td></tr>\n",
            i + 1, path(lang, l.rules.id, "team", &[l.slugs.of(r.id)]), crest(r.id, false), name(r.id), r.played(), r.wins, r.draws, r.losses, r.gf, r.ga, signed(f64::from(r.gf) - f64::from(r.ga)), r.points, signed(diff))
    }).collect();
    let cutoff = text::day(&site.forecast.preseason.cutoff, lang);
    let later = if site.forecast.preseason.reconstructed {
        say!(lang, "<p class=\"fine\">Worked out later, using only games before {cutoff}.</p>", "<p class=\"fine\">Nachträglich berechnet, nur mit Spielen vor dem {cutoff}.</p>", "<p class=\"fine\">Calcolato in seguito, solo con partite prima del {cutoff}.</p>")
    } else { String::new() };
    let caption = say!(lang, "After {k} matchdays. The last column: points against the prediction.", "Nach {k} Spieltagen. Letzte Spalte: Punkte zur Prognose.", "Dopo {k} giornate. Ultima colonna: punti rispetto alla previsione.");
    let heading = ["The season against the prediction.", "Die Saison gegen die Prognose.", "La stagione contro la previsione."][lang];
    format!("<header class=\"wrap opening\"><h1>{heading}</h1><p class=\"lead\">{lead}</p>{later}</header>\n<section class=\"wrap narrow standings\"><table><caption>{caption}</caption><thead><tr><th scope=\"col\" class=\"num\"></th><th scope=\"col\">{}</th>{heads}</tr></thead><tbody>\n{lines}</tbody></table></section>", ["Club", "Klub", "Club"][lang])
}

/// Texts of index.html in the language of the page.
pub fn notes(lang: usize) -> [(&'static str, String); 4] {
    let locales = ["en_GB", "de_CH", "it_IT"];
    [
        ("{{loading}}", ["Loading", "Wird geladen", "Caricamento"][lang].into()),
        ("{{old}}", ["This browser cannot show the whole site. Please update it and reload.", "Dieser Browser kann nicht die ganze Seite zeigen. Aktualisiere ihn und lade neu.", "Questo browser non può mostrare tutto il sito. Aggiornalo e ricarica."][lang].into()),
        ("{{script}}", ["The charts, films and simulations need JavaScript.", "Grafiken, Filme und Simulationen brauchen JavaScript.", "Grafici, filmati e simulazioni richiedono JavaScript."][lang].into()),
        ("{{locales}}", (0..LANGUAGES.len()).map(|l| format!("<meta property=\"og:locale{}\" content=\"{}\">\n", if l == lang { "" } else { ":alternate" }, locales[l])).collect()),
    ]
}

/// The way back up, below everything else.
pub fn way(steps: &[(&str, &str)]) -> String {
    format!("<p class=\"fine\">{}</p>\n", steps.iter().map(|(name, url)| link(url, name)).collect::<Vec<_>>().join(" \u{203a} "))
}
