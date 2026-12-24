//! Fixtures and results of La Liga. OpenLigaDB does not have the league, so three sources are put together: openfootball
//! knows every fixture, the table of the English Wikipedia every result, and the Italian article the days and kick-offs.
//! The answer has the form of OpenLigaDB, so that everything after it is the same for all leagues abroad.
use crate::{Result, leagues::League, parse::{CELL, Score, italian_date, pattern}, wikitext::{templates, without_notes}};
use regex::Regex;
use serde_json::{Value, json};
use std::{collections::{BTreeMap, BTreeSet}, sync::LazyLock};

pub const TABLE: &str = "Template:2026–27 La Liga table";
pub const CALENDAR: &str = "Primera División 2026-2027 (Spagna)";
/// Its list of top scorers is kept up to date better than many articles of clubs.
pub const ARTICLE: &str = "2026–27 La Liga";
pub const FIXTURES: &str = "https://raw.githubusercontent.com/openfootball/football.json/master/2026-27/es.1.json";

/// Id, the letters in the English table and the name in the Italian calendar.
const NAMES: [(&str, &str, &str); 20] = [
    ("ALA", "ALA", "Alavés"), ("ATH", "ATH", "Athletic Bilbao"), ("ATM", "ATM", "Atlético Madrid"), ("BAR", "BAR", "Barcellona"),
    ("BET", "BET", "Betis"), ("CEL", "CEL", "Celta Vigo"), ("DEP", "DEP", "Deportivo A Coruña"), ("ELC", "ELC", "Elche"),
    ("ESP", "ESP", "Espanyol"), ("GET", "GET", "Getafe"), ("LEV", "LEV", "Levante"), ("MLG", "MAL", "Málaga"),
    ("OSA", "OSA", "Osasuna"), ("RAC", "RAC", "Racing Santander"), ("RAY", "RAY", "Rayo Vallecano"), ("RMA", "RMA", "Real Madrid"),
    ("RSO", "RSO", "Real Sociedad"), ("SEV", "SEV", "Siviglia"), ("VAL", "VAL", "Valencia"), ("VIL", "VIL", "Villarreal"),
];

pattern!(ROUND, r"'''\s*(\d+)ª giornata\s*'''");
pattern!(DAY, r"^(\d{1,2})[º°]?\s+([a-z]{3})[a-z]*\.?");
pattern!(TIME, r"^(\d{1,2}):(\d{2})$");

/// What the Italian calendar says about a match.
#[derive(Debug, PartialEq)]
struct Entry {
    date: String,
    time: Option<(u32, u32)>,
    score: Option<Score>,
}

fn known(name: &str) -> Option<&'static str> {
    // The article also writes "Sivigla".
    let name = if name == "Sivigla" { "Siviglia" } else { name };
    NAMES.iter().find(|n| n.2 == name).map(|n| n.0)
}

fn results(table: &str) -> Result<BTreeMap<(&'static str, &'static str), Score>> {
    let text = without_notes(table);
    let id = |letters: &str| NAMES.iter().find(|n| n.1.eq_ignore_ascii_case(letters)).map(|n| n.0).ok_or_else(|| format!("{TABLE}: unknown club {letters}"));
    let (mut out, mut cells) = (BTreeMap::new(), 0);
    for (field, value) in templates(&text, "#invoke:Sports table").iter().flat_map(|t| &t.fields) {
        let Some((home, away)) = field.strip_prefix("match_").and_then(|p| p.split_once('_')) else { continue };
        let pair = (id(home)?, id(away)?);
        cells += 1;
        // A result may be a link. Everything else, such as the letter of a footnote, stands for a match to come.
        let shown = value.trim_matches(['[', ']']).rsplit('|').next().unwrap_or_default().trim();
        if let Some(c) = CELL.captures(shown) {
            out.insert(pair, (c[1].parse()?, c[2].parse()?));
        } else if shown.contains(|c: char| c.is_ascii_digit()) {
            return Err(format!("{TABLE}: strange result {home}-{away} {value}").into());
        }
    }
    if cells < 380 { return Err(format!("{TABLE}: {cells} of 380 matches").into()); }
    Ok(out)
}

/// Every match of the calendar, by matchday and clubs. Rounds not yet filled in still show last season's games.
fn calendar(article: &str) -> BTreeMap<(u64, &'static str, &'static str), Entry> {
    const MONTHS: [(&str, &str); 10] = [("gen", "gennaio"), ("feb", "febbraio"), ("mar", "marzo"), ("apr", "aprile"), ("mag", "maggio"), ("ago", "agosto"), ("set", "settembre"), ("ott", "ottobre"), ("nov", "novembre"), ("dic", "dicembre")];
    let text = without_notes(article);
    let (mut out, mut round, mut day) = (BTreeMap::new(), 0, None);
    for line in text.lines() {
        if let Some(c) = ROUND.captures(line) {
            (round, day) = (c[1].parse().unwrap_or(0), None);
            continue;
        }
        let cells: Vec<&str> = line.trim_start_matches('|').split("||").map(|c| c.rsplit('|').next().unwrap_or(c).trim()).collect();
        for cell in &cells {
            if let Some(c) = DAY.captures(&cell.to_lowercase()) && let Some(month) = MONTHS.iter().position(|m| m.0 == &c[2]) {
                day = italian_date(&format!("{} {}", &c[1], MONTHS[month].1), if month < 5 { "2027" } else { "2026" });
            }
        }
        let clubs = cells.iter().enumerate().find_map(|(i, c)| {
            // Some names have a hyphen of their own in other seasons, so every cut is tried.
            c.match_indices('-').find_map(|(at, _)| Some((i, known(c[..at].trim())?, known(c[at + 1..].trim())?)))
        });
        let (Some((i, home, away)), Some(date)) = (clubs, &day) else { continue };
        let last = cells.get(i + 1).copied().unwrap_or_default();
        let two = |p: &Regex| p.captures(last).and_then(|c| Some((c[1].parse().ok()?, c[2].parse().ok()?)));
        let score = CELL.captures(last).and_then(|c| Some((c[1].parse().ok()?, c[2].parse().ok()?)));
        out.insert((round, home, away), Entry { date: date.clone(), time: two(&TIME).filter(|t: &(u32, u32)| t.0 < 24 && t.1 < 60), score });
    }
    out
}

/// Hours that clocks in Spain are ahead of UTC. The season's changes are on 25 October 2026 and 28 March 2027.
fn ahead(date: &str) -> u32 {
    if ("2026-10-25".."2027-03-28").contains(&date) { 1 } else { 2 }
}

/// Days and results that the season article of a club tells, by club.
pub type Told = BTreeMap<String, Vec<(String, Score)>>;

/// The day of a game that was brought forward: the only one on which both clubs' articles have this result.
fn moved(told: &Told, home: &str, away: &str, score: Score, today: &str) -> Option<String> {
    let of = |club: &str| -> BTreeSet<&str> { told.get(club).into_iter().flatten().filter(|(d, s)| *s == score && d.as_str() <= today).map(|t| t.0.as_str()).collect() };
    let both: Vec<&str> = of(home).intersection(&of(away)).copied().collect();
    match both[..] { [day] => Some(day.into()), _ => None }
}

/// The matches in the form of OpenLigaDB. A match without a known kick-off starts at midnight.
pub fn matches(league: &League, fixtures: &Value, table: &str, article: &str, told: &Told, today: &str) -> Result<Value> {
    let (results, calendar) = (results(table)?, calendar(article));
    let list = fixtures["matches"].as_array().ok_or("openfootball: no matches")?;
    let (mut out, mut used) = (vec![], 0);
    for m in list {
        let text = |k: &str| m[k].as_str().ok_or_else(|| format!("openfootball: no {k}"));
        let club = |k: &str| -> Result<&crate::leagues::Club> {
            let name = text(k)?;
            league.clubs.iter().find(|c| c.past == name).ok_or_else(|| format!("openfootball: unknown club {name}").into())
        };
        let (home, away) = (club("team1")?, club("team2")?);
        let round: u64 = text("round")?.trim_start_matches("Matchday ").parse()?;
        let mut score = results.get(&(home.id, away.id)).copied();
        used += usize::from(score.is_some());
        // An entry is of this season if it agrees with the results or still has a kick-off. A played match lies in the past.
        let entry = calendar.get(&(round, home.id, away.id)).filter(|e| (e.score == score || e.time.is_some()) && (score.is_none() || e.date.as_str() <= today));
        let planned = text("date")?;
        let date = match (entry, score) {
            (Some(e), _) => e.date.clone(),
            (None, Some(s)) if planned > today => moved(told, home.id, away.id, s, today).unwrap_or_else(|| {
                println!("::warning::La Liga: {}-{} has a result, but no day yet", home.id, away.id);
                score = None;
                planned.into()
            }),
            _ => planned.into(),
        };
        let time = entry.and_then(|e| e.time).filter(|t| t.0 >= ahead(&date)).map_or("00:00:00".into(), |(h, min)| format!("{:02}:{min:02}:00", h - ahead(&date)));
        let result = score.map(|(h, a)| json!({"resultTypeID": 2, "pointsTeam1": h, "pointsTeam2": a}));
        out.push(json!({
            "matchDateTimeUTC": format!("{date}T{time}Z"), "group": {"groupOrderID": round}, "matchIsFinished": score.is_some(),
            "team1": {"teamId": home.number, "teamName": home.name}, "team2": {"teamId": away.number, "teamName": away.name},
            "matchResults": result.into_iter().collect::<Vec<_>>(), "goals": [],
        }));
    }
    if used != results.len() { return Err(format!("La Liga: {used} of {} results have a fixture", results.len()).into()); }
    place_early(&mut out, today);
    Ok(Value::Array(out))
}

/// A game brought forward by weeks counts for the matchday it was played on. Under its own number the site would take that
/// distant matchday for the latest one and leave the game out of today's table.
fn place_early(games: &mut [Value], today: &str) {
    let round = |m: &Value| m["group"]["groupOrderID"].as_u64().unwrap_or(0);
    let day = |m: &Value| m["matchDateTimeUTC"].as_str().unwrap_or_default().get(..10).unwrap_or_default().to_string();
    // A matchday has begun once most of its games are due.
    let begun = |k: u64, by: &str| {
        let days: Vec<String> = games.iter().filter(|m| round(m) == k).map(day).collect();
        !days.is_empty() && days.iter().filter(|d| d.as_str() <= by).count() * 2 >= days.len()
    };
    let moved: Vec<(usize, u64)> = games.iter().enumerate().filter(|(_, m)| m["matchIsFinished"] == true && !begun(round(m), today)).map(|(i, m)| {
        (i, (1..round(m)).rev().find(|&k| begun(k, &day(m))).unwrap_or(1))
    }).collect();
    for (i, k) in moved {
        games[i]["group"]["groupOrderID"] = k.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "| '''17ª giornata'''\n|-\n| rowspan=2 style=\"x\" | 20 dic.<ref name=a/> || Sivigla-Rayo Vallecano || 2-1\n|- style=\"y\"\n|  Betis-Alavés  || 0-0\n| '''18ª giornata'''\n| rowspan=1 | 4 gen.||Barcellona-Betis || 21:00\n| '''30ª giornata'''\n| rowspan=2 | 4 apr.|| Maiorca-Real Madrid || 2-1\n|-\n| Atlético Madrid-Barcellona  || 1-2";

    #[test]
    fn days_kick_offs_and_scores_of_the_calendar() {
        let c = calendar(PAGE);
        assert_eq!(c[&(17, "SEV", "RAY")], Entry { date: "2026-12-20".into(), time: None, score: Some((2, 1)) });
        assert_eq!(c[&(17, "BET", "ALA")].date, "2026-12-20");
        assert_eq!(c[&(18, "BAR", "BET")], Entry { date: "2027-01-04".into(), time: Some((21, 0)), score: None });
        assert_eq!(c.len(), 4, "clubs of last season are left out");
    }

    #[test]
    fn early_games_count_for_the_day_they_were_played() {
        let game = |k: u64, date: &str, played: bool| json!({"group": {"groupOrderID": k}, "matchDateTimeUTC": format!("{date}T00:00:00Z"), "matchIsFinished": played});
        let mut all = vec![game(14, "2026-11-29", true), game(15, "2026-12-06", true), game(16, "2026-12-13", false), game(23, "2026-12-02", true), game(23, "2027-02-07", false), game(23, "2027-02-07", false)];
        place_early(&mut all, "2026-12-13");
        assert_eq!(all.iter().map(|m| m["group"]["groupOrderID"].as_u64().unwrap()).collect::<Vec<_>>(), [14, 15, 16, 14, 23, 23]);
    }

    #[test]
    fn sources_are_joined_and_old_games_ignored() {
        let clubs = &crate::leagues::SPAIN.clubs;
        let name = |id: &str| clubs.iter().find(|c| c.id == id).unwrap().past;
        let game = |round: u32, date: &str, h: &str, a: &str| json!({"round": format!("Matchday {round}"), "date": date, "team1": name(h), "team2": name(a)});
        let mut table = String::from("{{#invoke:Sports table|main\n");
        for h in NAMES { for a in NAMES.iter().filter(|a| a.0 != h.0) {
            table += &format!("|match_{}_{} = {}\n", h.1, a.1, match (h.0, a.0) { ("SEV", "RAY") => "[[Some derby|2–1]]", ("BAR", "BET") => "[[Another|a]]", _ => "" });
        } }
        table += "}}";
        let fixtures = json!({"matches": [game(17, "2026-12-19", "SEV", "RAY"), game(18, "2027-01-03", "BAR", "BET"), game(30, "2027-04-07", "ATM", "BAR")]});
        let read = |table: &str, today: &str, told: &Told| matches(&crate::leagues::SPAIN, &fixtures, table, PAGE, told, today).unwrap();
        let out = read(&table, "2026-12-24", &Told::new());
        assert_eq!((&out[0]["matchDateTimeUTC"], &out[0]["matchResults"][0]["pointsTeam1"]), (&json!("2026-12-20T00:00:00Z"), &json!(2)));
        assert_eq!((&out[1]["matchDateTimeUTC"], &out[1]["matchIsFinished"]), (&json!("2027-01-04T20:00:00Z"), &json!(false)));
        // The calendar still has last season's 1-2 for this one.
        assert_eq!((&out[2]["matchDateTimeUTC"], &out[2]["matchIsFinished"]), (&json!("2027-04-07T00:00:00Z"), &json!(false)));
        // This one was brought forward. One article is not enough.
        let table = table.replace("|match_ATM_BAR = ", "|match_ATM_BAR = 3–2");
        let mut told = Told::from([("ATM".into(), vec![("2026-12-02".into(), (3, 2)), ("2026-11-01".into(), (3, 2))])]);
        assert_eq!(read(&table, "2026-12-24", &told)[2]["matchIsFinished"], false);
        told.insert("BAR".into(), vec![("2026-12-02".into(), (3, 2))]);
        let early = &read(&table, "2026-12-24", &told)[2];
        assert_eq!((&early["matchDateTimeUTC"], &early["matchIsFinished"]), (&json!("2026-12-02T00:00:00Z"), &json!(true)));
        // The table may know the result of a match before the calendar does.
        let table = table.replace("[[Another|a]]", "1–0");
        assert_eq!(read(&table, "2027-01-05", &told)[1]["matchDateTimeUTC"], "2027-01-04T20:00:00Z");
    }
}
