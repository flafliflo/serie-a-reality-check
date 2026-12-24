//! Who is likely to miss the next game because of the cards in the last one.
use crate::{live::Card, players::{key, plain}, rules::Rules, site::{SiteMatch, SitePlayer}, types::Map};
use std::collections::BTreeSet;

/// The player that a written name means, if only one fits: the full name, or "B. Cristante" for Bryan Cristante.
fn find<'a>(written: &str, squad: &[&'a SitePlayer]) -> Option<&'a SitePlayer> {
    let only = |test: &dyn Fn(&str) -> bool| {
        let mut hits = squad.iter().filter(|p| test(plain(&p.name)));
        hits.next().filter(|_| hits.next().is_none()).copied()
    };
    let full = key(written);
    let (first, last) = written.split_once(' ').map_or((String::new(), full.clone()), |(a, b)| (key(a), key(b)));
    if last.is_empty() {
        return None;
    }
    let initial = first.chars().next();
    let ends = |name: &str| name.rsplit_once(' ').is_some_and(|_| key(name).ends_with(&last)) || key(name) == last;
    only(&|name| key(name) == full).or_else(|| only(&|name| ends(name) && initial.is_none_or(|i| key(name).starts_with(i))))
}

/// Players sent off in the last league game of their club, or booked there for the card that means a ban.
/// Longer bans and those of other competitions are not known.
pub fn suspended(matches: &[SiteMatch], players: &[SitePlayer], cards: &Map<Vec<Card>>, rules: &Rules) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let clubs: BTreeSet<&str> = matches.iter().map(|m| m.home.as_str()).collect();
    for club in clubs {
        let last = matches.iter().filter(|m| m.score.is_some() && (m.home == club || m.away == club)).max_by_key(|m| (&m.date, &m.id));
        let Some((game, shown)) = last.and_then(|m| Some((m, cards.get(&m.id)?))) else { continue };
        let squad: Vec<&SitePlayer> = players.iter().filter(|p| p.team == club && !p.left).collect();
        for card in shown.iter().filter(|c| c.club == club) {
            let Some(p) = find(&card.player, &squad) else { continue };
            let full = p.yellow.is_some_and(|n| n > 0 && rules.bans.next(n - 1, game.matchday.saturating_sub(1)));
            if card.red || full {
                out.insert(p.id.clone());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{PREMIER_LEAGUE, SERIE_A};
    use serde_json::json;

    fn player(name: &str, team: &str, yellow: u32) -> SitePlayer {
        serde_json::from_value(json!({"id": format!("{team}:{name}"), "name": name, "team": team, "position": null, "left": false, "apps": 9, "goals": 0, "conceded": null, "yellow": yellow, "last": null, "projection": {}})).unwrap()
    }

    fn game(home: &str, away: &str, matchday: usize, played: bool) -> SiteMatch {
        SiteMatch { id: format!("{home}-{away}"), matchday, date: format!("2026-12-{matchday:02}"), home: home.into(), away: away.into(), score: played.then_some((1, 0)), goals: vec![], kickoff: None, figures: Default::default(), video: None, watch: None, before: None }
    }

    fn card(club: &str, player: &str, red: bool) -> Card {
        Card { club: club.into(), player: player.into(), red }
    }

    #[test]
    fn a_red_card_or_the_fifth_yellow_one() {
        let players = [player("Bryan Cristante", "ROM", 5), player("Paulo Dybala", "ROM", 4), player("Gianluca Mancini", "ROM", 2), player("Bremer", "JUV", 1)];
        let games = [game("ROM", "JUV", 16, true), game("JUV", "ROM", 17, false), game("ROM", "LAZ", 15, true)];
        let cards = Map::from([
            ("ROM-JUV".to_string(), vec![card("ROM", "B. Cristante", false), card("ROM", "Paulo Dybala", false), card("JUV", "Bremer", true)]),
            // An older game: that ban is over.
            ("ROM-LAZ".to_string(), vec![card("ROM", "G. Mancini", true)]),
        ]);
        let ids = |rules| suspended(&games, &players, &cards, rules).into_iter().collect::<Vec<_>>();
        assert_eq!(ids(&SERIE_A), ["JUV:Bremer", "ROM:Bryan Cristante"]);
        assert_eq!(ids(&PREMIER_LEAGUE).len(), 2);
    }

    #[test]
    fn a_name_must_fit_one_player() {
        let players = [player("Marcus Thuram", "INT", 0), player("Lautaro Martínez", "INT", 0), player("Josep Martínez", "INT", 0)];
        let squad: Vec<&SitePlayer> = players.iter().collect();
        let found = |name: &str| find(name, &squad).map(|p| p.name.as_str());
        assert_eq!([found("L. Martinez"), found("Lautaro Martinez"), found("Martinez"), found("Thuram"), found("A. Bastoni"), found("")], [Some("Lautaro Martínez"), Some("Lautaro Martínez"), None, Some("Marcus Thuram"), None, None]);
    }
}
