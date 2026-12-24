//! One file per page and language: title, description, readable text and structured data. The app replaces the text once it runs.
use model::address::{BASE, LANGUAGES, ORIGIN, Slugs, path};
use model::cup::Cup;
use model::glance::{by_title, derby, next_round, predicted, table};
use model::rules::Rules;
use model::site::{Glance, GoalKind, Index, Site, SiteMatch, SitePlayer};
use model::text;
use serde_json::{Value, json};

pub struct League {
    pub rules: &'static Rules,
    pub site: Site,
    pub slugs: Slugs,
    pub glance: Glance,
}

impl League {
    /// Clubs, players and games for the search. Players who left are only found on the page of their club.
    pub fn index(&self) -> Index {
        let (site, of) = (&self.site, |id: &str| self.slugs.of(id).to_string());
        let place = |id: &str| site.teams.iter().position(|t| t.id == id).unwrap_or(0);
        Index {
            league: self.rules.id.into(),
            name: self.rules.name.into(),
            clubs: site.teams.iter().map(|t| (t.id.clone(), t.name.clone(), of(&t.id))).collect(),
            players: site.players.iter().filter(|p| !p.left).map(|p| (p.name.clone(), place(&p.team), of(&p.id))).collect(),
            games: site.matches.iter().map(|m| (place(&m.home), place(&m.away), m.date.clone(), of(&m.id))).collect(),
        }
    }
}

pub struct Page {
    /// Empty on the front page. Names the data to load first.
    pub league: String,
    pub lang: usize,
    /// The address in every language.
    urls: [String; 3],
    /// Another file than the address says, for the entrance and for unknown addresses.
    other: Option<&'static str>,
    title: String,
    description: String,
    pub text: String,
    data: Vec<Value>,
    /// Whether search engines should know it.
    listed: bool,
    updated: String,
    /// Id of the club the page is about.
    club: Option<String>,
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

impl Page {
    pub fn file(&self) -> String {
        self.other.map_or_else(|| format!("{}index.html", self.urls[self.lang].strip_prefix(BASE).unwrap_or_default()), String::from)
    }

    /// The picture next to a link, drawn by `tools/share.mjs`. A club without one shows its competition.
    fn picture(&self) -> &str {
        let there = |id: &&str| std::path::Path::new("web/share").join(format!("{id}.jpg")).exists();
        self.club.as_deref().filter(there).unwrap_or(if self.league.is_empty() { "calciometro" } else { &self.league })
    }

    pub fn head(&self) -> String {
        let (title, description, url) = (escape(&self.title), escape(&self.description), format!("{ORIGIN}{}", self.urls[self.lang]));
        let mut out = format!("<title>{title}</title>\n<meta name=\"description\" content=\"{description}\">\n<meta property=\"og:title\" content=\"{title}\">\n<meta property=\"og:description\" content=\"{description}\">\n");
        out += &format!("<link rel=\"alternate\" type=\"application/rss+xml\" href=\"{ORIGIN}{BASE}{}/feed.xml\">\n", LANGUAGES[self.lang]);
        if self.other == Some("404.html") {
            return out + "<meta name=\"robots\" content=\"noindex\">\n";
        }
        out += &format!("<meta property=\"og:image\" content=\"{ORIGIN}{BASE}share/{}.jpg\">\n<meta property=\"og:url\" content=\"{url}\">\n<link rel=\"canonical\" href=\"{url}\">\n", self.picture());
        if !self.listed {
            out += "<meta name=\"robots\" content=\"noindex\">\n";
        }
        for (l, u) in LANGUAGES.iter().zip(&self.urls) {
            out += &format!("<link rel=\"alternate\" hreflang=\"{l}\" href=\"{ORIGIN}{u}\">\n");
        }
        // The entrance picks the language of the visitor.
        let any = if self.league.is_empty() { BASE } else { &self.urls[0] };
        out += &format!("<link rel=\"alternate\" hreflang=\"x-default\" href=\"{ORIGIN}{any}\">\n");
        for d in &self.data {
            out += &format!("<script type=\"application/ld+json\">{}</script>\n", d.to_string().replace("</", "<\\/"));
        }
        out
    }
}

pub fn sitemap(pages: &[Page]) -> String {
    let rows: String = pages.iter().filter(|p| p.listed && p.other.is_none()).map(|p| format!("<url><loc>{ORIGIN}{}</loc><lastmod>{}</lastmod></url>\n", p.urls[p.lang], p.updated)).collect();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{rows}</urlset>\n")
}

/// `say!(lang, "English {x}", "Deutsch {x}", "Italiano {x}")`
macro_rules! say {
    ($lang:expr, $en:literal, $de:literal, $it:literal $(,)?) => {
        model::text::one_article(match $lang { 0 => format!($en), 1 => format!($de), _ => format!($it) })
    };
}

mod cup;
mod first;
mod subscriptions;
pub use first::notes;
pub use subscriptions::write_subscriptions;

fn percent(p: f64) -> String {
    match p { p if p < 0.005 => "<1%".into(), p if p > 0.995 => ">99%".into(), p => format!("{:.0}%", (p * 100.).round()) }
}

fn decimal(n: f64, lang: usize) -> String {
    let s = format!("{n:.1}");
    if lang == 0 { s } else { s.replace('.', ",") }
}

fn signed(n: f64) -> String {
    let n = n.round() as i64;
    match n { 0 => "0".into(), n if n > 0 => format!("+{n}"), n => format!("\u{2212}{}", -n) }
}

fn link(url: &str, text: &str) -> String {
    format!("<a href=\"{url}\">{}</a>", escape(text))
}

fn list(items: impl IntoIterator<Item = String>) -> String {
    let rows: String = items.into_iter().map(|i| format!("<li>{i}</li>")).collect();
    if rows.is_empty() { rows } else { format!("<ul>{rows}</ul>\n") }
}

fn crumbs(steps: &[(&str, &str)]) -> Value {
    let items: Vec<Value> = steps.iter().enumerate().map(|(i, (name, url))| json!({"@type": "ListItem", "position": i + 1, "name": name, "item": format!("{ORIGIN}{url}")})).collect();
    json!({"@context": "https://schema.org", "@type": "BreadcrumbList", "itemListElement": items})
}

/// One competition in one language.
struct Writer<'a> {
    l: &'a League,
    lang: usize,
}

impl Writer<'_> {
    fn name(&self, id: &str) -> &str {
        self.l.site.teams.iter().find(|t| t.id == id).map_or("", |t| text::club(id, &t.name, self.lang))
    }
    fn url(&self, page: &str, id: &str) -> String {
        path(self.lang, self.l.rules.id, page, &[self.l.slugs.of(id)])
    }
    fn club(&self, id: &str) -> String {
        link(&self.url("team", id), self.name(id))
    }
    fn player(&self, p: &SitePlayer) -> String {
        link(&self.url("player", &p.id), &p.name)
    }
    fn pair(&self, m: &SiteMatch) -> String {
        format!("{} \u{2013} {}", self.name(&m.home), self.name(&m.away))
    }
    /// A game with its date and its score or chances.
    fn game(&self, m: &SiteMatch) -> String {
        let rest = match (m.score, self.l.site.forecast.fixtures.iter().find(|f| f.id == m.id)) {
            (Some((x, y)), _) => format!(" {x}:{y}"),
            (None, Some(f)) => format!(": {} / {} / {}", percent(f.p_home), percent(f.p_draw), percent(f.p_away)),
            _ => String::new(),
        };
        format!("{}, {}{}", text::day(&m.date, self.lang), link(&self.url("match", &m.id), &self.pair(m)), escape(&rest))
    }

    fn page(&self, page: &str, id: &str, title: String, description: String, body: String) -> Page {
        let league = self.l.rules.name;
        let urls = [0, 1, 2].map(|lang| path(lang, self.l.rules.id, page, &[self.l.slugs.of(id)]));
        let home = self.url("home", "");
        let mut steps = vec![("Calciometro", path(self.lang, "", "home", &[])), (league, home.clone())];
        let parent = match page { "match" => Some("matches"), "player" => Some("players"), _ => None };
        if let Some(p) = parent {
            steps.push((self.word(p), self.url(p, "")));
        }
        if page != "home" {
            steps.push((&title, urls[self.lang].clone()));
        }
        let steps: Vec<(&str, &str)> = steps.iter().map(|(a, b)| (*a, b.as_str())).collect();
        Page {
            data: vec![crumbs(&steps)],
            title: format!("{title} | {}Calciometro", if title.contains(league) { String::new() } else { format!("{league} | ") }),
            text: first::page(self.l.rules.id, self.lang, page, &self.menu(), &match page { "home" => first::hero(self.l, self.lang), "season" => first::season(self.l, self.lang), _ => first::opening(page, &title, &description) }, &(body + &first::way(&steps[..2]))),
            league: self.l.rules.id.into(), lang: self.lang, other: None, listed: true, club: None, updated: self.l.site.updated.get(..10).unwrap_or_default().into(), urls, description,
        }
    }

    /// The pages in the menu, like `nav` in the app.
    fn menu(&self) -> Vec<&'static str> {
        let mut all = vec!["season", "matches", "forecast", "players"];
        if !self.l.site.transfers.is_empty() { all.push("transfers"); }
        if self.l.rules.id == "serie-a" { all.push("moments"); }
        all
    }

    fn word(&self, page: &str) -> &'static str {
        let words = match page {
            "season" => ["Season", "Saison", "Stagione"], "matches" => ["Games", "Spiele", "Partite"], "forecast" => ["Forecast", "Prognose", "Previsione"],
            "players" => ["Players", "Spieler", "Giocatori"], "transfers" => ["Transfers", "Transfers", "Mercato"], "moments" => ["Moments", "Momente", "Momenti"],
            "duel" => ["Player against opponent", "Spieler gegen Gegner", "Giocatore contro avversario"], _ => ["Method and sources", "Methode und Quellen", "Metodo e fonti"],
        };
        words[self.lang]
    }

    /// Leader, favourite, surprise and next big game as sentences.
    fn news(&self) -> String {
        let g = &self.l.glance;
        let club = |p: &model::site::Place| self.club(&p.id);
        let (lead, points, k) = (club(&g.leader), g.leader.value, g.matchday);
        let (fav, chance) = (club(&g.favourite), percent(g.favourite.value));
        let (best, extra) = (club(&g.surprise), signed(g.surprise.value));
        let mut rows = vec![
            say!(self.lang, "Leader after {k} matchdays: {lead}, {points} points", "An der Spitze nach {k} Spieltagen: {lead}, {points} Punkte", "In testa dopo {k} giornate: {lead}, {points} punti"),
            say!(self.lang, "Title favourite: {fav}, {chance}", "Titelfavorit: {fav}, {chance}", "Favorita per il titolo: {fav}, {chance}"),
            say!(self.lang, "Biggest surprise: {best}, {extra} points against the prediction", "Grösste Überraschung: {best}, {extra} Punkte zur Prognose", "La sorpresa: {best}, {extra} punti sulla previsione"),
        ];
        if let Some(m) = g.next.as_ref().and_then(|n| next_round(&self.l.site).into_iter().find(|m| self.l.slugs.of(&m.id) == n.slug)) {
            let game = self.game(m);
            rows.push(say!(self.lang, "Next big game: {game}", "Nächstes grosses Spiel: {game}", "La prossima grande partita: {game}"));
        }
        list(rows)
    }

    fn all(&self) -> Vec<Page> {
        let (l, lang, league) = (self.l, self.lang, self.l.rules.name);
        let (site, k) = (&l.site, l.site.forecast.matchday);
        let season = site.season.replace('-', "/");
        let mut out = vec![];

        let mut sections = self.menu();
        sections.extend(["duel", "method"]);
        let menu = list(sections.iter().map(|p| link(&self.url(p, ""), self.word(p))));
        let clubs = list(predicted(site).into_iter().map(|id| self.club(id)));
        out.push(self.page("home", "",
            say!(lang, "{league} {season}: prediction against reality", "{league} {season}: Prognose gegen Wirklichkeit", "{league} {season}: previsione contro realtà"),
            say!(lang, "Which clubs and players of the {league} are beating the prediction, and how the season is likely to end. Updated after every matchday.", "Welche Klubs und Spieler der {league} besser sind als die Prognose und wie die Saison wohl endet. Nach jedem Spieltag neu.", "Quali club e giocatori della {league} battono la previsione e come finirà probabilmente la stagione. Aggiornato dopo ogni giornata."),
            format!("{}{menu}{clubs}", self.news())));

        let rows = table(site, k);
        out.push(self.page("season", "",
            say!(lang, "{league} {season}: the table against the prediction", "{league} {season}: Tabelle gegen Prognose", "{league} {season}: la classifica contro la previsione"),
            say!(lang, "The {league} table after {k} matchdays, next to the places predicted before the season.", "Die Tabelle der {league} nach {k} Spieltagen neben den vor der Saison erwarteten Plätzen.", "La classifica della {league} dopo {k} giornate accanto ai posti previsti prima del via."),
            String::new()));

        let next = next_round(site);
        let day = next.first().map_or(k, |m| m.matchday);
        let last = site.matches.iter().filter(|m| m.matchday == k && m.score.is_some()).map(|m| self.game(m));
        out.push(self.page("matches", "",
            say!(lang, "{league}: games and chances", "{league}: Spiele und Chancen", "{league}: partite e probabilità"),
            say!(lang, "Chances for matchday {day} of the {league} (home win, draw, away win) and the latest results.", "Chancen für den {day}. Spieltag der {league} (Heimsieg, Remis, Auswärtssieg) und die letzten Ergebnisse.", "Probabilità per la {day}ª giornata di {league} (vittoria in casa, pareggio, vittoria in trasferta) e gli ultimi risultati."),
            list(next.iter().map(|m| self.game(m))) + &list(last)));

        let title = by_title(site);
        let (fav, chance) = (self.name(title[0]), percent(site.forecast.current.teams[title[0]].title));
        out.push(self.page("forecast", "",
            say!(lang, "{league} forecast: who wins the title?", "{league}-Prognose: Wer wird Meister?", "Previsione {league}: chi vince il titolo?"),
            say!(lang, "{fav} have the best chance of winning the {league}: {chance}. Forecast of the final table for every club.", "{fav} hat die besten Chancen auf den Titel in der {league}: {chance}. Prognose der Schlusstabelle für jeden Klub.", "{fav} ha le migliori probabilità di vincere la {league}: {chance}. Previsione della classifica finale per ogni club."),
            list(title.iter().map(|id| {
                let t = &site.forecast.current.teams[*id];
                let (club, points, title, down) = (self.club(id), decimal(t.exp_points, lang), escape(&percent(t.title)), escape(&percent(t.relegation)));
                say!(lang, "{club}: {points} points expected, title {title}, relegation {down}", "{club}: {points} Punkte erwartet, Titel {title}, Abstieg {down}", "{club}: {points} punti previsti, titolo {title}, retrocessione {down}")
            }))));

        let mut scorers: Vec<&SitePlayer> = site.players.iter().filter(|p| !p.left && p.goals.is_some()).collect();
        scorers.sort_by_key(|p| (std::cmp::Reverse(p.goals), &p.name));
        out.push(self.page("players", "",
            say!(lang, "{league} players against their prediction", "{league}: Spieler gegen ihre Prognose", "{league}: i giocatori contro la previsione"),
            say!(lang, "Goals of every {league} player compared with the number predicted before the season.", "Die Tore jedes Spielers der {league} im Vergleich zur Prognose vor der Saison.", "I gol di ogni giocatore della {league} rispetto alla previsione prima del via."),
            list(scorers.iter().take(50).map(|p| format!("{}, {}: {}", self.player(p), self.club(&p.team), self.goals(p))))));

        for section in &sections[4..] {
            let (title, description) = match *section {
                "transfers" => (say!(lang, "{league} transfers {season}", "{league}: Transfers {season}", "Mercato {league} {season}"),
                    say!(lang, "Which new players of the {league} are worth their move, by goals against the prediction.", "Welche Neuzugänge der {league} sich gelohnt haben, gemessen an Toren gegen die Prognose.", "Quali nuovi acquisti della {league} hanno reso, in base ai gol rispetto alla previsione.")),
                "moments" => (say!(lang, "{league}: moments that stay", "{league}: Momente, die bleiben", "{league}: momenti che restano"),
                    say!(lang, "Official videos of the {league}: this season, pure joy and legends.", "Offizielle Videos der {league}: diese Saison, pure Freude und Legenden.", "Video ufficiali della {league}: questa stagione, pura gioia e leggende.")),
                "duel" => (say!(lang, "{league}: one player, one opponent", "{league}: ein Spieler, ein Gegner", "{league}: un giocatore, un avversario"),
                    say!(lang, "How likely any {league} player is to score against any opponent, home and away.", "Wie wahrscheinlich jeder Spieler der {league} gegen jeden Gegner trifft, zu Hause und auswärts.", "Quanto è probabile che un giocatore della {league} segni contro ogni avversario, in casa e in trasferta.")),
                _ => (say!(lang, "Method and sources of the {league} forecast", "Methode und Quellen der {league}-Prognose", "Metodo e fonti della previsione {league}"),
                    say!(lang, "How the {league} forecast is made, how accurate it is and where the data comes from.", "Wie die Prognose der {league} entsteht, wie genau sie ist und woher die Daten stammen.", "Come nasce la previsione della {league}, quanto è precisa e da dove vengono i dati.")),
            };
            out.push(self.page(section, "", title, description, menu.clone()));
        }

        for t in &site.teams {
            out.push(self.team(&t.id, &rows));
        }
        out.extend(site.players.iter().map(|p| self.person(p)));
        out.extend(site.matches.iter().map(|m| self.match_page(m)));
        out
    }

    fn goals(&self, p: &SitePlayer) -> String {
        let (n, lang) = (p.goals.unwrap_or(0), self.lang);
        let word = [["goal", "Tor", "gol"], ["goals", "Tore", "gol"]][usize::from(n != 1)][lang];
        match &p.projection.rates {
            Some(r) => { let e = decimal(r.expected_goals, lang); say!(lang, "{n} {word}, {e} predicted", "{n} {word}, erwartet {e}", "{n} {word}, previsti {e}") }
            None => format!("{n} {word}"),
        }
    }

    fn team(&self, id: &str, rows: &[model::glance::Row]) -> Page {
        let (site, lang, league) = (&self.l.site, self.lang, self.l.rules.name);
        let (club, p, t) = (self.name(id), &site.forecast.performance[id], &site.forecast.current.teams[id]);
        let (place, then, points, extra) = (rows.iter().position(|r| r.id == id).map_or(0, |i| i + 1), p.preseason_rank, p.points, signed(p.diff));
        let (title, top, down) = (escape(&percent(t.title)), escape(&percent(t.top4)), escape(&percent(t.relegation)));
        let mut squad: Vec<&SitePlayer> = site.players.iter().filter(|p| p.team == id && !p.left).collect();
        squad.sort_by_key(|p| (std::cmp::Reverse(p.goals), &p.name));
        let mut games: Vec<&SiteMatch> = site.matches.iter().filter(|m| m.home == id || m.away == id).collect();
        games.sort_by_key(|m| &m.date);
        let body = format!("<p>{}</p>\n{}{}",
            say!(lang, "Title {title}, top four {top}, relegation {down}.", "Titel {title}, Top 4 {top}, Abstieg {down}.", "Titolo {title}, prime quattro {top}, retrocessione {down}."),
            list(squad.iter().map(|p| self.player(p))), list(games.iter().map(|m| self.game(m))));
        let mut page = self.page("team", id,
            say!(lang, "{club}: table, forecast and squad", "{club}: Tabelle, Prognose und Kader", "{club}: classifica, previsione e rosa"),
            say!(lang, "{club} in the {league}: place {place} with {points} points, predicted in place {then}. {extra} points against the prediction.", "{club} in der {league}: Platz {place} mit {points} Punkten, erwartet auf Platz {then}. {extra} Punkte zur Prognose.", "{club} in {league}: {place}º posto con {points} punti, previsto al {then}º. {extra} punti sulla previsione."),
            body);
        page.club = Some(id.into());
        page.data.push(json!({"@context": "https://schema.org", "@type": "SportsTeam", "name": club, "sport": "Soccer", "url": format!("{ORIGIN}{}", page.urls[lang]), "memberOf": {"@type": "SportsOrganization", "name": league}}));
        page
    }

    fn person(&self, p: &SitePlayer) -> Page {
        let (lang, league, who, club) = (self.lang, self.l.rules.name, &p.name, self.name(&p.team));
        let goals = self.goals(p);
        let games: Vec<String> = self.l.site.matches.iter().filter(|m| m.goals.iter().any(|g| g.player == *who && g.kind != GoalKind::Own && (if g.home { &m.home } else { &m.away }) == &p.team)).map(|m| self.game(m)).collect();
        let description = if p.goals.is_some() {
            say!(lang, "{who} ({club}) in the {league}: {goals}. Chance of scoring against every opponent.", "{who} ({club}) in der {league}: {goals}. Torchance gegen jeden Gegner.", "{who} ({club}) in {league}: {goals}. Probabilità di segnare contro ogni avversario.")
        } else {
            say!(lang, "{who} ({club}) in the {league}: season and next opponent.", "{who} ({club}) in der {league}: Saison und nächster Gegner.", "{who} ({club}) in {league}: stagione e prossimo avversario.")
        };
        let mut page = self.page("player", &p.id,
            say!(lang, "{who}, {club}: goals and forecast", "{who}, {club}: Tore und Prognose", "{who}, {club}: gol e previsione"),
            description, format!("<p>{}</p>\n{}", self.club(&p.team), list(games)));
        page.listed = !p.left;
        page.club = Some(p.team.clone());
        page.data.push(json!({"@context": "https://schema.org", "@type": "Person", "name": who, "url": format!("{ORIGIN}{}", page.urls[lang])}));
        if !p.left && let Some(person) = page.data.last_mut() {
            person["memberOf"] = json!({"@type": "SportsTeam", "name": club});
        }
        page
    }

    fn match_page(&self, m: &SiteMatch) -> Page {
        let (lang, league, pair, k) = (self.lang, self.l.rules.name, self.pair(m), m.matchday);
        let (home, away, day) = (self.name(&m.home), self.name(&m.away), text::day(&m.date, lang));
        let year = m.date.get(..4).unwrap_or_default();
        let known = derby(m).map(|d| format!(" {d}.")).unwrap_or_default();
        let (title, description) = match (m.score, self.l.site.forecast.fixtures.iter().find(|f| f.id == m.id)) {
            (Some((x, y)), _) => (format!("{pair} {x}:{y}"),
                say!(lang, "{league}, matchday {k}, {day} {year}: {home} {x}, {away} {y}.{known} Goals and match rating.", "{league}, {k}. Spieltag, {day} {year}: {home} gegen {away} {x}:{y}.{known} Tore und Spielnote.", "{league}, {k}ª giornata, {day} {year}: {home}-{away} {x}-{y}.{known} Gol e voto alla partita.")),
            (None, Some(f)) => {
                let (h, d, a) = (percent(f.p_home), percent(f.p_draw), percent(f.p_away));
                (say!(lang, "{pair}: forecast", "{pair}: Prognose", "{pair}: pronostico"),
                    say!(lang, "{league}, matchday {k}, {day} {year}: {home} win {h}, draw {d}, {away} win {a}.{known}", "{league}, {k}. Spieltag, {day} {year}: Sieg {home} {h}, Remis {d}, Sieg {away} {a}.{known}", "{league}, {k}ª giornata, {day} {year}: vince {home} {h}, pareggio {d}, vince {away} {a}.{known}"))
            }
            _ => (pair.clone(), say!(lang, "{league}, matchday {k}, {day} {year}.{known}", "{league}, {k}. Spieltag, {day} {year}.{known}", "{league}, {k}ª giornata, {day} {year}.{known}")),
        };
        let goals = list(m.goals.iter().map(|g| {
            let own = if g.kind == GoalKind::Own { [", own goal", ", Eigentor", ", autogol"][lang] } else { "" };
            format!("{}\u{2032} {}{own} ({})", escape(&g.minute), escape(&g.player), self.name(if g.home { &m.home } else { &m.away }))
        }));
        let before = m.before.filter(|_| m.score.is_some()).map(|p| {
            let [h, d, a] = p.map(|p| escape(&percent(p)));
            say!(lang, "<p>Forecast before the game: {home} {h}, draw {d}, {away} {a}.</p>\n", "<p>Prognose vor dem Spiel: {home} {h}, Remis {d}, {away} {a}.</p>\n", "<p>Previsione prima della partita: {home} {h}, pareggio {d}, {away} {a}.</p>\n")
        }).unwrap_or_default();
        let mut page = self.page("match", &m.id, title, description, format!("<p>{}, {}</p>\n{before}{goals}", self.club(&m.home), self.club(&m.away)));
        let team = |name: &str| json!({"@type": "SportsTeam", "name": name});
        page.data.push(json!({"@context": "https://schema.org", "@type": "SportsEvent", "name": pair, "sport": "Soccer", "startDate": m.kickoff.as_deref().unwrap_or(&m.date),
            "url": format!("{ORIGIN}{}", page.urls[lang]), "homeTeam": team(home), "awayTeam": team(away), "superEvent": {"@type": "SportsEvent", "name": format!("{league} {}", self.l.site.season.replace('-', "/"))}}));
        page
    }
}

fn front(leagues: &[League], cup: Option<&Cup>, lang: usize) -> Page {
    let names = leagues.iter().map(|l| l.rules.name).chain(cup.map(|_| model::cup::NAME)).collect::<Vec<_>>().join(", ");
    let body: String = leagues.iter().map(|l| {
        let w = Writer { l, lang };
        format!("<h2>{}</h2>\n{}", link(&w.url("home", ""), l.rules.name), w.news())
    }).chain(cup.map(|c| cup::news(c, lang))).collect();
    let description = say!(lang, "Football against the prediction: {names}. Which clubs and players are beating it and how the season is likely to end.", "Fussball gegen die Prognose: {names}. Welche Klubs und Spieler besser sind und wie die Saison wohl endet.", "Il calcio contro la previsione: {names}. Quali club e giocatori fanno meglio e come finirà probabilmente la stagione.");
    Page {
        league: String::new(), lang, urls: [0, 1, 2].map(|l| path(l, "", "home", &[])), other: None, listed: true, club: None,
        title: say!(lang, "Calciometro: forecasts for {names}", "Calciometro: Prognosen für {names}", "Calciometro: previsioni per {names}"),
        text: first::page("", lang, "home", &[], &first::worlds(lang), &body),
        description,
        data: vec![json!({"@context": "https://schema.org", "@type": "WebSite", "name": "Calciometro", "url": format!("{ORIGIN}{BASE}")})],
        updated: leagues.iter().filter_map(|l| l.site.updated.get(..10)).max().unwrap_or_default().into(),
    }
}

pub fn all(leagues: &[League], cup: Option<&Cup>) -> Vec<Page> {
    let mut out: Vec<Page> = (0..3).map(|lang| front(leagues, cup, lang)).collect();
    out.push(Page { other: Some("index.html"), ..front(leagues, cup, 0) });
    out.push(Page {
        other: Some("404.html"), listed: false, league: "none".into(), title: "Calciometro".into(), data: vec![],
        text: first::page("", 0, "missing", &[], &first::missing(), ""), ..front(leagues, cup, 0)
    });
    if let Some(cup) = cup {
        out.extend((0..3).flat_map(|lang| cup::all(cup, lang)));
    }
    for l in leagues {
        out.extend((0..3).flat_map(|lang| Writer { l, lang }.all()));
    }
    out
}
