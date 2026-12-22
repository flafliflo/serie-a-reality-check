//! How much a coming game promises, how good a played one was, and what the papers could write. All from our own numbers.
use crate::analysis::{by_performance, timeline};
use crate::data::{by_diff, diff, fc, fixture, latest, name, next_round, now, perf, rank_now, site};
use crate::fmt::{day, num, percent, signed};
use crate::i18n::{article, pick};
use crate::router::href;
use crate::t;
use model::site::SiteMatch;

const DERBIES: [(&str, &str, &str); 6] = [
    ("INT", "MIL", "Derby della Madonnina"), ("LAZ", "ROM", "Derby della Capitale"), ("JUV", "TOR", "Derby della Mole"),
    ("INT", "JUV", "Derby d\u{2019}Italia"), ("BOL", "FIO", "Derby dell\u{2019}Appennino"), ("NAP", "ROM", "Derby del Sole"),
];

/// Are these the same two clubs, whoever plays at home?
pub fn same(m: (&str, &str), a: &str, b: &str) -> bool {
    m == (a, b) || m == (b, a)
}

pub fn derby(m: &SiteMatch) -> Option<&'static str> {
    DERBIES.iter().find(|d| same((d.0, d.1), &m.home, &m.away)).map(|d| d.2)
}

/// Strength of a pairing from 0 to 1. The weaker side counts double.
fn quality(m: &SiteMatch) -> f64 {
    let q = |id: &str| ((now(id).exp_points - 30.) / 50.).clamp(0., 1.);
    let (a, b) = (q(&m.home), q(&m.away));
    (a + b + a.min(b)) / 3.
}

/// Anticipation from 0 to 10: strong clubs, an open result and a derby raise it.
pub fn hype(m: &SiteMatch) -> f64 {
    let open = fixture(&m.id).map_or(0.5, |f| 1. - (f.p_home - f.p_away).abs());
    (6. * quality(m) + 4. * open + if derby(m).is_some() { 1. } else { 0. }).min(10.)
}

pub fn highlight(round: &[&'static SiteMatch]) -> Option<&'static SiteMatch> {
    round.iter().copied().max_by(|a, b| hype(a).total_cmp(&hype(b)))
}

/// The last meetings since 2021, newest first: date, home club, goals, away club.
pub fn meetings(a: &str, b: &str) -> Vec<(&'static str, &'static str, (u8, u8), &'static str)> {
    let past = site().past.iter().map(|p| (p.0.as_str(), p.1.as_str(), (p.3, p.4), p.2.as_str()));
    let here = site().matches.iter().filter_map(|m| Some((m.date.as_str(), m.home.as_str(), m.score?, m.away.as_str())));
    let mut v: Vec<_> = past.chain(here).filter(|x| same((x.1, x.3), a, b)).collect();
    v.sort_by(|x, y| y.0.cmp(x.0));
    v
}

pub enum Reason {
    Late { player: String, minute: String },
    Turnaround(&'static str),
    Upset(&'static str, f64),
    Goals(u32),
}

pub struct Rating {
    pub game: &'static SiteMatch,
    pub score: f64,
    pub reasons: Vec<Reason>,
}

/// The mark from the facts of a game. `chance` is how likely this result was.
fn mark(goals: u32, late: bool, turnaround: bool, chance: f64, quality: f64) -> f64 {
    let bonus = |on: bool| if on { 1.3 } else { 0. };
    (3.2 + 0.55 * f64::from(goals.min(6)) + bonus(late) + bonus(turnaround) + 2. * (1. - chance) + 1.2 * quality).clamp(1., 10.)
}

/// Mark from 1 to 10 for a played game.
pub fn rate(game: &'static SiteMatch) -> Option<Rating> {
    let (x, y) = game.score?;
    let total = u32::from(x) + u32::from(y);
    let winner: Option<&'static str> = match x.cmp(&y) {
        std::cmp::Ordering::Greater => Some(&game.home),
        std::cmp::Ordering::Less => Some(&game.away),
        std::cmp::Ordering::Equal => None,
    };
    let pair = fc().matchups.get(&game.home).and_then(|m| m.get(&game.away));
    let chance = pair.map_or(0.4, |p| if x > y { p.p_home } else if x < y { p.p_away } else { p.p_draw });
    let goals: Vec<_> = timeline(site(), &game.home).into_iter().filter(|t| t.game.id == game.id).collect();
    // Goals can be missing in the source. Then only the score counts.
    let full = goals.len() == total as usize;
    let decisive = goals.iter().rfind(|t| match winner {
        Some(w) => {
            let home = w == game.home;
            let (own, other) = if home { (t.us, t.them) } else { (t.them, t.us) };
            t.goal.home == home && own == u32::from(x.min(y)) + 1 && other <= u32::from(x.min(y))
        }
        None => t.us == t.them,
    });
    let late = decisive.filter(|t| full && t.base >= 85);
    let turned = winner.filter(|w| full && goals.iter().any(|t| if *w == game.home { t.us < t.them } else { t.us > t.them }));
    let mut reasons = Vec::new();
    if let Some(w) = turned {
        reasons.push(Reason::Turnaround(w));
    }
    if let Some(t) = late {
        reasons.push(Reason::Late { player: t.goal.player.clone(), minute: t.goal.minute.clone() });
    }
    if let Some(w) = winner.filter(|_| chance < 0.25) {
        reasons.push(Reason::Upset(w, chance));
    }
    if total >= 5 {
        reasons.push(Reason::Goals(total));
    }
    Some(Rating { game, score: mark(total, late.is_some(), turned.is_some(), chance, quality(game)), reasons })
}

/// Played games, best first.
pub fn best_games(only: Option<usize>) -> Vec<Rating> {
    let mut v: Vec<_> = site().matches.iter().filter(|m| only.is_none_or(|k| m.matchday == k)).filter_map(rate).collect();
    v.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.game.id.cmp(&b.game.id)));
    v
}

pub fn reason(r: &Reason) -> String {
    match r {
        Reason::Late { player, minute } => t!("{player}, minute {minute}", "{player} in der {minute}. Minute", "{player} al {minute}\u{2019}"),
        Reason::Turnaround(id) => { let c = name(id); t!("{c} came from behind", "{c} dreht das Spiel", "Rimonta: {c}") }
        Reason::Upset(id, p) => { let (c, p) = (name(id), percent(*p)); t!("Upset by {c} ({p})", "Überraschung durch {c} ({p})", "Sorpresa: {c} ({p})") }
        Reason::Goals(n) => t!("{n} goals", "{n} Tore", "{n} gol"),
    }
}

pub struct Story {
    pub title: String,
    pub text: String,
    pub link: String,
}

/// Headlines for the front page. The first one is the lead.
pub fn front_page() -> Vec<Story> {
    let mut page = Vec::new();
    if let Some(r) = best_games(Some(latest())).into_iter().next() {
        let m = r.game;
        let (h, a) = (name(&m.home), name(&m.away));
        let (x, y) = m.score.unwrap_or_default();
        let title = match r.reasons.first() {
            Some(Reason::Turnaround(id)) => { let (c, il) = (name(id), article(id, true)); t!("{c} turn it around", "{c} dreht das Spiel", "{il} la ribalta") }
            Some(Reason::Late { player, minute }) => t!("{player} strikes in minute {minute}", "{player} trifft in der {minute}. Minute", "{player} colpisce al {minute}\u{2019}"),
            Some(Reason::Upset(id, _)) => { let c = name(id); t!("{c} stun everyone", "{c} überrascht alle", "{c}, che sorpresa") }
            Some(Reason::Goals(n)) => t!("{n} goals in one game", "{n} Tore in einem Spiel", "{n} gol in una partita"),
            None => t!("{h} against {a} was the best game", "{h} gegen {a} war das beste Spiel", "{h} contro {a}, la partita migliore"),
        };
        let mark = num(r.score, 1);
        let text = t!("{h} {x}\u{2013}{y} {a}. Our mark: {mark} out of 10, the best of the matchday.", "{h} \u{2013} {a} {x}:{y}. Unsere Note: {mark} von 10, die beste des Spieltags.", "{h}-{a} {x}-{y}. Il nostro voto: {mark} su 10, il migliore della giornata.");
        page.push(Story { title, text, link: href("team", &m.home) });
    }
    let best = by_performance()[0];
    let (club, extra, place, then) = (name(best), signed(perf(best).diff, 0), rank_now(best), perf(best).preseason_rank);
    page.push(Story {
        title: t!("{club}: {extra} points against the forecast", "{club}: {extra} Punkte gegenüber der Prognose", "{club}: {extra} punti sulla previsione"),
        text: t!("Expected in place {then}, now in place {place}.", "Erwartet auf Platz {then}, jetzt auf Platz {place}.", "Previsione: {then}º posto. Oggi: {place}º posto."),
        link: href("team", best),
    });
    if let Some(p) = by_diff().first() {
        let (who, goals, club) = (&p.name, p.goals.unwrap_or(0), name(&p.team));
        let expected = num(f64::from(goals) - diff(p).unwrap_or(0.), 1);
        page.push(Story {
            title: t!("{who} cannot stop scoring", "{who} trifft und trifft", "{who} non si ferma più"),
            text: t!("{goals} goals for {club}. The forecast said {expected}.", "{goals} Tore für {club}. Die Prognose sagte {expected}.", "{goals} gol per {club}. La previsione diceva {expected}."),
            link: href("player", &p.id),
        });
    }
    let top = crate::data::table(latest())[0].id;
    let favourite = fc().current.teams.keys().max_by(|a, b| now(a).title.total_cmp(&now(b).title)).map_or(top, String::as_str);
    let (lead, fav, p) = (name(top), name(favourite), percent(now(favourite).title));
    page.push(Story {
        title: if top == favourite { t!("{lead} lead and stay favourites", "{lead} führt und bleibt Favorit", "{lead} in testa e favorita") } else { t!("{lead} lead, {fav} are favourites", "{lead} führt, {fav} ist Favorit", "{lead} in testa, {fav} favorita") },
        text: t!("{fav} win the title in {p} of our simulations.", "{fav} wird in {p} unserer Simulationen Meister.", "{fav} vince lo scudetto nel {p} delle nostre simulazioni."),
        link: crate::router::to("forecast", ""),
    });
    if let Some(m) = highlight(&next_round()) {
        let (h, a, date) = (name(&m.home), name(&m.away), day(&m.date));
        page.push(Story {
            title: t!("Next: {h} against {a}", "Als Nächstes: {h} gegen {a}", "Prossima sfida: {h}-{a}"),
            text: derby(m).map_or_else(|| t!("The game to watch on {date}.", "Das Spiel, das du am {date} sehen solltest.", "La partita da vedere il {date}."), |d| format!("{d}, {date}.")),
            link: href("match", &m.id),
        });
    }
    page
}

/// Days until a date, counted on the visitor's calendar. Nothing for days gone by.
pub fn countdown(iso: &str) -> Option<String> {
    let now = js_sys::Date::new_0();
    let today = js_sys::Date::utc(f64::from(now.get_full_year()), f64::from(now.get_month())) + f64::from(now.get_date() - 1) * 864e5;
    let days = ((js_sys::Date::parse(iso) - today) / 864e5).round();
    match days as i64 {
        0 if days == 0. => Some(pick("today", "heute", "oggi").into()),
        1 => Some(pick("tomorrow", "morgen", "domani").into()),
        n if n > 1 => Some(t!("in {n} days", "in {n} Tagen", "tra {n} giorni")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drama_lifts_the_mark() {
        let dull = mark(0, false, false, 0.3, 0.2);
        let wild = mark(5, true, true, 0.15, 0.8);
        assert!(dull < 5.5 && wild > 9. && wild <= 10., "{dull} {wild}");
        assert!(mark(3, false, false, 0.7, 0.5) < mark(3, false, false, 0.1, 0.5));
    }

    #[test]
    fn a_pairing_is_the_same_both_ways() {
        assert!(same(("INT", "MIL"), "MIL", "INT") && same(("INT", "MIL"), "INT", "MIL") && !same(("INT", "MIL"), "INT", "JUV"));
    }
}
