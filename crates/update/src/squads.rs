//! League records of every player from the squad and statistics templates.
use crate::{Result, parse::pattern, wikitext::{links, only, templates, without_notes}};
use model::{players::{key, plain}, types::LastSeason};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, sync::LazyLock};

pattern!(COMPETITION, r"^Serie [AB](?:\+play-off)?$");

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Row {
    /// Article title. It joins the seasons and is dropped from this season's rows afterwards.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub id: String,
    pub name: String,
    pub team_id: String,
    pub position: Option<String>,
    pub nationality: Option<String>,
    pub number: Option<u32>,
    pub left_club: bool,
    pub apps: Option<u32>,
    pub goals: Option<u32>,
    pub conceded: Option<u32>,
    pub yellow: Option<u32>,
    pub red: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub squad_target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_season: Option<LastSeason>,
}

type Squad = (BTreeMap<String, Row>, BTreeMap<String, BTreeSet<String>>);

fn id(team: &str, target: &str) -> String {
    format!("{team}:{}", target.replace(' ', "_"))
}

fn filled(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.into())
}

/// Squad members by article title, and the titles behind every other way to write a name.
fn squad(text: &str, team: &str) -> Result<Squad> {
    let (mut exact, mut aliases) = (BTreeMap::new(), BTreeMap::<String, BTreeSet<String>>::new());
    for row in templates(text, "Calciatore in rosa") {
        let written = row.get("nome");
        let raw = written.replace("''", "");
        let raw = raw.trim();
        // An empty line of the template that nobody has filled in yet.
        if raw.is_empty() {
            continue;
        }
        let (target, display) = links(raw).first().copied().unwrap_or((raw, raw));
        let position = match row.get("ruolo") { "P" | "GK" => Some("GK"), "D" | "DF" => Some("DF"), "C" | "MF" => Some("MF"), "A" | "FW" => Some("FW"), _ => None };
        exact.insert(target.to_string(), Row {
            target: Some(target.into()),
            id: id(team, target),
            name: plain(target).into(),
            team_id: team.into(),
            position: position.map(String::from),
            nationality: filled(row.get("nazione")),
            number: row.get("n").trim_matches(['\'', ' ']).parse().ok(),
            left_club: written.contains("''"),
            ..Row::default()
        });
        for alias in [target, display, plain(target)] {
            aliases.entry(key(alias)).or_default().insert(target.into());
            if let Some((first, rest)) = alias.split_once(' ').filter(|(f, r)| !f.is_empty() && !r.is_empty()) {
                let initial: String = first.chars().take(1).collect();
                aliases.entry(key(&(initial + rest))).or_default().insert(target.into());
            }
        }
    }
    Ok((exact, aliases))
}

/// Competition and rows of one club article. Squad members without statistics are added for the current season.
pub fn rows(text: &str, team: &str, current: bool, warnings: &mut Vec<String>) -> Result<(String, Vec<Row>)> {
    let text = without_notes(text);
    let (squad, aliases) = squad(&text, team)?;
    let table = only(templates(&text, "Statistiche dei giocatori"), "player table")?;
    let leagues = table.fields.iter().filter_map(|(k, v)| Some((k.strip_prefix("competizione")?.parse::<usize>().ok()?, v))).filter(|(n, v)| *n > 0 && COMPETITION.is_match(v)).collect();
    let (group, competition) = only(leagues, "league column")?;
    let (mut players, mut joined, mut unmatched) = (Vec::<Row>::new(), BTreeSet::new(), vec![]);
    for row in table.args.iter().filter(|r| !r.is_empty()) {
        let name = only(templates(row, "Sortname"), "player name in a row")?;
        let stats = only(templates(row, "Sommastat"), "statistics in a row")?;
        let parts: Vec<String> = name.args.iter().map(|s| s.replace("''", "").trim().to_string()).collect();
        if parts.is_empty() {
            return Err("a statistics row without a name".into());
        }
        let short = parts[..parts.len().min(2)].join(" ");
        let mut target = parts.get(2).filter(|p| !p.is_empty()).unwrap_or(&short).clone();
        let mut member = target.clone();
        if !squad.contains_key(&member) {
            let written = aliases.get(&key(&target)).or_else(|| if target.contains('(') { None } else { aliases.get(&key(&short)) });
            if let Some(one) = written.filter(|c| c.len() == 1).and_then(|c| c.first()) {
                member = one.clone();
                if parts.len() < 3 {
                    target = member.clone();
                }
            }
        }
        let numbers = stats.args.get(4 * (group - 1)..4 * group).ok_or("a statistics row that is too short")?;
        let value = |i: usize| -> Result<i32> { if numbers[i] == "-" { Ok(0) } else { Ok(numbers[i].parse().map_err(|_| format!("bad number '{}'", numbers[i]))?) } };
        let count = |i: usize| -> Result<Option<u32>> { Ok(Some(u32::try_from(value(i)?).map_err(|_| format!("Negative player count: {team} {target}"))?)) };
        // Goals conceded by a goalkeeper are written as a negative number, "-0" included.
        let keeper = numbers[1].starts_with('-') && numbers[1] != "-";
        let mut p = squad.get(&member).cloned().unwrap_or_default();
        p.position = p.position.or_else(|| keeper.then(|| "GK".into()));
        p.left_club |= row.contains("''");
        p.conceded = if keeper { Some(value(1)?.unsigned_abs()) } else { (p.position.as_deref() == Some("GK")).then_some(0) };
        (p.apps, p.goals, p.yellow, p.red) = (count(0)?, if keeper { Some(0) } else { count(1)? }, count(2)?, count(3)?);
        let known = squad.contains_key(&member);
        // An unlinked initial and surname alone cannot identify a transfer between clubs.
        let vague = !known && parts.len() < 3 && parts[0].contains('.');
        p.target = Some(if vague { format!("{team}:{target}") } else { target.clone() });
        (p.id, p.name, p.team_id) = (id(team, &target), plain(&target).into(), team.into());
        p.squad_target = (known && member != target).then(|| member.clone());
        if !known {
            unmatched.push(target);
        }
        joined.insert(member);
        if let Some(old) = players.iter_mut().find(|o| o.target == p.target) {
            let show = |r: &Row| format!("{} apps/{} goals", r.apps.unwrap_or(0), r.goals.unwrap_or(0));
            warnings.push(format!("{team} {}: duplicate statistics rows ({} and {}), totals unknown", p.target.as_deref().unwrap_or(""), show(old), show(&p)));
            (old.apps, old.goals, old.conceded, old.yellow, old.red) = (None, None, None, None, None);
        } else {
            players.push(p);
        }
    }
    if current {
        if !unmatched.is_empty() {
            warnings.push(format!("{team}: {} statistics rows without a squad match: {}", unmatched.len(), unmatched.join(", ")));
        }
        players.extend(squad.into_iter().filter(|(t, _)| !joined.contains(t)).map(|(_, r)| r));
    }
    Ok((competition.clone(), players))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const TABLE: &str = "{{Statistiche dei giocatori
|Competizione1=Coppa Italia|Competizione2=Serie A
| ''{{Sortname|N.|González|Nicolás González (calciatore 1998)|nolink=1}}''
{{Sommastat|8|2|1|0|4|1|-|0}}
| {{Sortname|L.|Ferri|nolink=1}}
{{Sommastat|0|-|-|-|1|-0|-|-}}}}";

    #[test]
    fn statistics_and_squad_belong_together() {
        let squad = "{{Calciatore in rosa|n=4|nome=[[Nicolás González (calciatore 1998)|Nico González]]\n|ruolo=A|nazione=ARG}}";
        let (competition, list) = rows(&format!("{squad}{TABLE}"), "ATA", false, &mut vec![]).unwrap();
        let [forward, keeper] = &list[..] else { panic!("two players") };
        assert_eq!(competition, "Serie A");
        assert_eq!(forward.target.as_deref(), Some("Nicolás González (calciatore 1998)"));
        assert_eq!((&forward.name[..], forward.apps, forward.goals, forward.yellow), ("Nicolás González", Some(4), Some(1), Some(0)));
        assert_eq!((forward.left_club, forward.position.as_deref(), forward.number), (true, Some("FW"), Some(4)));
        assert_eq!((&keeper.name[..], keeper.conceded, keeper.position.as_deref(), keeper.goals, keeper.left_club), ("L. Ferri", Some(0), Some("GK"), Some(0), false));
    }

    #[test]
    fn only_statistics_need_a_name() {
        let nameless = TABLE.replace("L.|Ferri|nolink=1", "nome=L.|cognome=Ferri");
        assert!(rows(&nameless, "ATA", true, &mut vec![]).unwrap_err().to_string().contains("without a name"));
        let unfilled = format!("{{{{Calciatore in rosa|n=|nazione=|nome=|ruolo=}}}}{TABLE}");
        assert_eq!(rows(&unfilled, "ATA", true, &mut vec![]).unwrap().1.len(), 2);
    }

    #[test]
    fn accents_join_but_nothing_is_guessed() {
        let squad = "{{Calciatore in rosa|nome=[[Footballer (1998)|Nicolás González]]|ruolo=C|n=14}}";
        let table = TABLE.replace("Nicolás González (calciatore 1998)", "Nicolas Gonzalez");
        assert_eq!(rows(&format!("{squad}{table}"), "ATA", false, &mut vec![]).unwrap().1[0].position.as_deref(), Some("MF"));
        assert_eq!(rows(&table, "ATA", false, &mut vec![]).unwrap().1[0].position, None);
    }
}
