//! Updates the data files the website is built from.
//!   cargo run --release -p update                 live sources, every competition
//!   cargo run --release -p update -- bundesliga   only one, by its id
//!   cargo run --release -p update -- --offline    saved sample in .cache/raw
//!   cargo run --release -p update -- check        names games whose result should be there by now
//!   cargo run --release -p update -- next         seconds until the next result check, or none
//!   cargo run --release -p update -- calls        what the model said before every played game, where it is missing
//!   cargo run --release -p update -- backtest     repeats the tuning and the accuracy checks
//!   cargo run --release -p update -- forecast     the forecast again from the saved data
//!   cargo run --release -p update -- stats        statistics of finished games, needs HIGHLIGHTLY_KEY
//!   cargo run --release -p update -- live DIR     watches the games of today, DIR is a clone with the branch `live`
mod abroad;
mod archive;
mod backtest;
mod clubs;
mod english;
mod europe;
mod extras;
mod fetch;
mod leagues;
mod live;
mod moves;
mod notable;
mod parse;
mod research;
mod season;
mod spain;
mod squads;
mod wikitext;

use model::{fit::Settings, forecast, players, rules::{LEAGUES, Rules, SERIE_A}, site::Extras, types::{Fixture, Forecast, History, Map, Players, Season}};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{fs, path::Path, time::SystemTime};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Every competition has its own folder, so that none can disturb another.
fn dir(rules: &Rules) -> String {
    format!("data/{}", rules.id)
}

fn load<T: DeserializeOwned>(rules: &Rules, name: &str) -> Result<T> {
    let path = format!("{}/{name}.json", dir(rules));
    parse_json(&fs::read(&path).map_err(|e| format!("{path}: {e}"))?, name)
}

/// None if there is no such file yet. A broken one is an error, because later checks compare with it.
fn saved<T: DeserializeOwned>(rules: &Rules, name: &str) -> Result<Option<T>> {
    if Path::new(&dir(rules)).join(format!("{name}.json")).exists() { load(rules, name).map(Some) } else { Ok(None) }
}

fn parse_json<T: DeserializeOwned>(bytes: &[u8], name: &str) -> Result<T> {
    Ok(serde_json::from_slice(bytes).map_err(|e| format!("{name}: {e}"))?)
}

fn bytes(value: &impl Serialize) -> Result<Vec<u8>> {
    let mut out = serde_json::to_vec(value)?;
    out.push(b'\n');
    Ok(out)
}

/// For files in which every value is known. NaN and infinity would be written as null, so null is a failed calculation.
fn numbers(value: &impl Serialize, name: &str) -> Result<Vec<u8>> {
    fn complete(v: &Value) -> bool {
        match v {
            Value::Null => false,
            Value::Array(list) => list.iter().all(complete),
            Value::Object(map) => map.values().all(complete),
            _ => true,
        }
    }
    if complete(&serde_json::to_value(value)?) { bytes(value) } else { Err(format!("{name}: a number is not finite").into()) }
}

/// New files that are written only when all of them are complete.
#[derive(Default)]
struct Files(Vec<(&'static str, Vec<u8>)>);

impl Files {
    fn changed(&self, rules: &Rules) -> bool {
        self.0.iter().any(|(name, new)| fs::read(format!("{}/{name}.json", dir(rules))).ok().as_ref() != Some(new))
    }

    fn save(self, rules: &Rules) -> Result<()> { self.save_to(&dir(rules)) }

    fn save_to(mut self, dir: &str) -> Result<()> {
        // The season goes last. Until then the next update starts from the old one.
        self.0.sort_by_key(|f| f.0 == "season");
        fs::create_dir_all(dir)?;
        let paths = |name: &str| (format!("{dir}/{name}.json.new"), format!("{dir}/{name}.json"));
        for (name, content) in &self.0 {
            fs::write(paths(name).0, content)?;
        }
        for (name, _) in &self.0 {
            let (new, path) = paths(name);
            fs::rename(new, path)?;
        }
        Ok(())
    }
}

/// UTC time as ISO text.
fn iso(seconds: u64) -> String {
    let (days, rest) = ((seconds / 86_400) as i64, seconds % 86_400);
    // Civil date from a day count, after Howard Hinnant.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y}-{m:02}-{d:02}T{:02}:{:02}:{:02}+00:00", rest / 3600, rest / 60 % 60, rest % 60)
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stamp {
    generated_at: Option<String>,
}

#[derive(Deserialize)]
struct Tuned {
    settings: Settings,
}

fn previous(rules: &Rules) -> Result<season::Previous> {
    let Some(old) = saved::<Season>(rules, "season")? else { return Ok(season::Previous::default()) };
    Ok(season::Previous { players: saved(rules, "players")?.unwrap_or_default(), played: old.matches.into_iter().filter(|m| m.score().is_some()).map(|m| m.id).collect() })
}

/// Writes the new data with the forecast that follows from it.
fn finish(rules: &Rules, mut docs: season::Documents, extra: Option<Vec<u8>>, online: bool) -> Result<()> {
    let cached = saved::<History>(rules, "history")?.map(|h| h.archive).unwrap_or_default();
    docs.history.archive = archive::complete(rules, cached, None, online)?;
    docs.season.generated_at = saved::<Stamp>(rules, "season")?.and_then(|s| s.generated_at);
    let collect = |docs: &season::Documents| -> Result<Files> {
        let mut files = vec![("season", bytes(&docs.season)?), ("players", bytes(&docs.players)?), ("history", bytes(&docs.history)?), ("validation", bytes(&docs.validation)?)];
        if let Some(extra) = &extra { files.push(("extras", extra.clone())); }
        Ok(Files(files))
    };
    let mut files = collect(&docs)?;
    // Compare after adding the midpoint check so identical updates keep their timestamp.
    let [(_, season), (_, squads), (_, history), ..] = &files.0[..] else { unreachable!("five files") };
    let (season, squads, history): (Season, Players, History) = (parse_json(season, "season")?, parse_json(squads, "players")?, parse_json(history, "history")?);
    let settings = match saved::<Tuned>(rules, "backtest")? {
        Some(t) => t.settings,
        // The first update of a new league also finds its settings.
        None => {
            let result = bytes(&backtest::run(&history, &season, &squads, rules)?)?;
            let settings = parse_json::<Tuned>(&result, "backtest")?.settings;
            files.0.push(("backtest", result));
            settings
        }
    };
    let (f, cv) = forecast::forecast(&history, &season, rules, &settings, forecast::DRAWS)?;
    let mut p = players::project(&squads, &season, &f.matchups, &cv, rules);
    let extras: Option<Extras> = match extra { Some(ref raw) => Some(parse_json(raw, "extras")?), None => saved(rules, "extras")? };
    let check = notable::refresh(rules, &season, &squads, &mut p, extras.as_ref());
    let mut validation = serde_json::to_value(&docs.validation)?;
    validation["notable"] = serde_json::to_value(check)?;
    files.0.iter_mut().find(|f| f.0 == "validation").unwrap().1 = bytes(&validation)?;
    let changed = files.changed(rules);
    if changed {
        docs.season.generated_at = Some(iso(now()));
        files.0.iter_mut().find(|f| f.0 == "season").unwrap().1 = bytes(&docs.season)?;
    }
    files.0.extend([("forecast", numbers(&f, "forecast")?), ("projections", numbers(&p, "projections")?)]);
    let known = saved::<Map<[f64; 3]>>(rules, "calls")?;
    if changed || known.is_none() {
        let published = saved::<Forecast>(rules, "forecast")?.map(|f| f.fixtures).unwrap_or_default();
        let calls = keep_calls(backtest::calls(&history, &season, rules, &settings)?, &known.unwrap_or_default(), &published);
        files.0.push(("calls", numbers(&calls, "calls")?));
    }
    files.save(rules)?;
    println!("{}: {} matches played, {} warnings. {}", rules.name, f.based_on_matches, docs.validation.warnings.len(), if changed { "The data has changed." } else { "Nothing new." });
    Ok(())
}

/// A call must not change once the game is played. New ones come from the forecast that was on the site before the
/// result; only without one does the value count that was worked out afterwards from earlier games.
fn keep_calls(worked_out: Map<[f64; 3]>, known: &Map<[f64; 3]>, published: &[Fixture]) -> Map<[f64; 3]> {
    worked_out.into_iter().map(|(id, later)| {
        let shown = || published.iter().find(|f| f.id == id).map(|f| [f.p_home, f.p_draw, f.p_away].map(|p| model::math::round(p, 4)));
        let call = known.get(&id).copied().or_else(shown).unwrap_or(later);
        (id, call)
    }).collect()
}

fn italy(offline: bool) -> Result<()> {
    let web = fetch::Web::new();
    let inputs = fetch::load(&web, offline.then_some(Path::new(".cache/raw")))?;
    let docs = season::documents(&inputs, &previous(&SERIE_A)?)?;
    let old: Option<Extras> = saved(&SERIE_A, "extras")?;
    let kept = old.as_ref().map(bytes).transpose()?;
    let extra = match extras::build((!offline).then_some(&web), &inputs.pages, &docs.players.players, old.map(|e| e.careers).unwrap_or_default()) {
        Ok(new) => bytes(&new)?,
        Err(e) => {
            println!("::warning::Kept previous transfers and careers: {e}");
            kept.ok_or(e)?
        }
    };
    finish(&SERIE_A, docs, Some(extra), !offline)
}

fn foreign(league: &leagues::League, cache: Option<&Path>) -> Result<()> {
    let previous = previous(league.rules)?;
    let known = previous.players.prior_pages.keys().cloned().collect();
    let web = fetch::Web::new();
    let inputs = fetch::abroad(&web, league, &known, cache)?;
    let lineups = saved::<model::live::Statistics>(league.rules, "statistics")?.map(|s| s.lineups).unwrap_or_default();
    let docs = abroad::documents(league, &inputs, &previous, &lineups)?;
    let extra = saved::<Extras>(league.rules, "extras").and_then(|old| {
        let before = old.map_or(0, |e| e.careers.len());
        bytes(&moves::build(&web, league, cache, &inputs.pages, &docs.players.players, before)?)
    });
    let extra = match extra {
        Ok(new) => Some(new),
        Err(e) => {
            println!("::warning::{}: transfers and careers could not be updated: {e}", league.rules.name);
            if matches!(Path::new(&dir(league.rules)).join("extras.json").try_exists(), Ok(false)) {
                Some(bytes(&Extras { transfers: vec![], careers: Default::default() })?)
            } else { None }
        }
    };
    finish(league.rules, docs, extra, cache.is_none())
}

/// Updates every competition, or the one that is named. A failing one does not stop the others.
fn update(only: Option<&str>, offline: bool) -> Result<()> {
    let mut failed = vec![];
    for rules in LEAGUES.into_iter().filter(|r| only.is_none_or(|o| o == r.id)) {
        let done = match leagues::ALL.iter().find(|l| l.rules == rules) {
            Some(league) => foreign(league, std::env::var_os("SOURCE_CACHE").as_deref().map(Path::new)),
            None => italy(offline),
        };
        if let Err(e) = done {
            println!("::error::{}: {e}", rules.name);
            failed.push(rules.name);
        }
    }
    // Old data stays in place, so the others can still be published.
    let all = LEAGUES.iter().filter(|r| only.is_none_or(|o| o == r.id)).count();
    if failed.len() < all { Ok(()) } else { Err(format!("not updated: {}", failed.join(", ")).into()) }
}

fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The free plan is enough for live scores of one league. The others get their statistics afterwards.
fn feeds() -> Vec<(&'static Rules, live::Feed)> {
    let italy = live::Feed { number: "115669", clubs: clubs::CLUBS.iter().map(|c| (c.id, c.name)).collect(), counted: vec![] };
    let abroad = leagues::ALL.iter().filter_map(|l| Some((l.rules, live::Feed { number: l.live?, clubs: l.clubs.iter().map(|c| (c.id, c.name)).collect(), counted: l.counted.to_vec() })));
    std::iter::once((&SERIE_A, italy)).chain(abroad).collect()
}

fn statistics() -> Result<()> {
    let Some(mut api) = live::Api::new() else {
        println!("No key, no statistics.");
        return Ok(());
    };
    for (i, (rules, feed)) in feeds().into_iter().enumerate() {
        let mut all: model::live::Statistics = saved(rules, "statistics")?.unwrap_or_default();
        // On a match day of the first league the requests belong to its live scores.
        if i == 0 && live::busy(&all, now()) {
            println!("Games today, statistics wait.");
            break;
        }
        let Some(season) = saved::<Season>(rules, "season")? else { continue };
        let played: Vec<(String, String)> = season.matches.into_iter().filter(|m| m.score().is_some()).map(|m| (m.date, m.id)).collect();
        match live::complete(&mut api, &feed, &mut all, &played, now()) {
            Ok(added) => println!("{}: {added} games added, {} of {} have statistics, {} requests left.", rules.name, all.games.len(), played.len(), api.left),
            Err(e) => println!("::warning::{}: {e}", rules.name),
        }
        if !all.listed.is_empty() {
            Files(vec![("statistics", numbers(&all, "statistics")?)]).save(rules)?;
        }
    }
    Ok(())
}

/// Whether an open game lies within a day of today. Sources sometimes disagree by a day about a game that was moved.
fn game_near(season: &Season, now: u64) -> bool {
    let days = [now.saturating_sub(86_400), now, now + 86_400].map(|t| iso(t)[..10].to_string());
    season.matches.iter().any(|m| m.score().is_none() && days.contains(&m.date))
}

fn watch(dir: &Path) -> Result<()> {
    if !game_near(&load(&SERIE_A, "season")?, now()) {
        println!("No games around today, nothing to ask for.");
        return Ok(());
    }
    let Some(mut api) = live::Api::new() else {
        println!("No key, no live scores.");
        return Ok(());
    };
    let old = fs::read(dir.join("live.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
    live::watch(&mut api, &feeds()[0].1, old, &now, &std::thread::sleep, &|l| live::publish(dir, l))
}

/// The forecast again from the saved data, after a change to the model.
fn recalculate(rules: &Rules) -> Result<()> {
    let (season, tuned): (Season, Tuned) = (load(rules, "season")?, load(rules, "backtest")?);
    let (f, cv) = forecast::forecast(&load(rules, "history")?, &season, rules, &tuned.settings, forecast::DRAWS)?;
    let squads = load(rules, "players")?;
    let projections = players::project(&squads, &season, &f.matchups, &cv, rules);
    let mut files = notable_files(rules, &season, &squads, projections)?;
    files.0.push(("forecast", numbers(&f, "forecast")?));
    files.save(rules)
}

fn notable_files(rules: &Rules, season: &Season, squads: &Players, mut projections: model::types::Projections) -> Result<Files> {
    let check = notable::refresh(rules, season, squads, &mut projections, saved::<Extras>(rules, "extras")?.as_ref());
    let mut validation: Value = load(rules, "validation")?;
    validation["notable"] = serde_json::to_value(check)?;
    Ok(Files(vec![("validation", bytes(&validation)?), ("projections", numbers(&projections, "projections")?)]))
}

/// Replay the current player check without refitting the club forecast or contacting a source.
fn replay_notable(rules: &Rules) -> Result<()> {
    notable_files(rules, &load(rules, "season")?, &load(rules, "players")?, load(rules, "projections")?)?.save(rules)
}

fn tune(rules: &Rules) -> Result<()> {
    let result = backtest::run(&load(rules, "history")?, &load(rules, "season")?, &load(rules, "players")?, rules)?;
    Files(vec![("backtest", bytes(&result)?)]).save(rules)
}

/// Games played before yesterday that still have no result, as "2026-12-20 LAZ-ROM". Yesterday's may still be on their way.
fn overdue(season: &Value, now: u64) -> Vec<String> {
    let yesterday = &iso(now.saturating_sub(86_400))[..10];
    let text = |m: &Value, key: &str| m[key].as_str().unwrap_or_default().to_string();
    let late = |m: &&Value| m["homeGoals"].is_null() && m["date"].as_str().is_some_and(|d| d < yesterday);
    season["matches"].as_array().into_iter().flatten().filter(late).map(|m| format!("{} {}-{}", text(m, "date"), text(m, "home"), text(m, "away"))).collect()
}

fn next_look(seasons: &[Value], now: u64) -> Option<u64> {
    let wait = |game: &Value| {
        if game.get("homeGoals") != Some(&Value::Null) { return None }
        if let Some(kickoff) = game["kickoff"].as_str() {
            let start = live::seconds(kickoff)?;
            if now >= start + 8 * 3600 { return None }
            let first = start + 125 * 60;
            return Some(if now > first { 30 * 60 } else { (first - now).max(300) });
        }
        // Without a kickoff, try several times on match day and once after midnight.
        let date = game["date"].as_str()?;
        let day = live::seconds(&format!("{date}T00:00:00Z"))?;
        [(14, 30), (16, 30), (18, 45), (20, 15), (22, 15), (23, 15), (24, 15)]
            .into_iter().filter_map(|(h, m)| (day + h * 3600 + m * 60).checked_sub(now))
            .find(|&delay| delay >= 300)
    };
    seasons.iter().filter_map(|s| s["matches"].as_array()).flatten()
        .filter_map(wait).min().filter(|&delay| delay <= 86_400)
}

fn season_value(id: &str) -> Result<Value> {
    let path = format!("data/{id}/season.json");
    parse_json(&fs::read(&path).map_err(|e| format!("{path}: {e}"))?, &path)
}

fn next() -> Result<()> {
    let seasons = LEAGUES.into_iter().map(|r| r.id).chain([model::cup::ID])
        .map(season_value).collect::<Result<Vec<_>>>()?;
    match next_look(&seasons, now()) {
        Some(delay) => println!("{delay}"),
        None => println!("none"),
    }
    Ok(())
}

/// One line per competition with missing results, for the report of the workflow.
fn check() -> Result<()> {
    for (id, name) in LEAGUES.into_iter().map(|r| (r.id, r.name)).chain([(model::cup::ID, model::cup::NAME)]) {
        let late = overdue(&season_value(id)?, now());
        if !late.is_empty() {
            println!("- {name}: {} without a result ({})", late.len(), late.iter().take(5).cloned().collect::<Vec<_>>().join(", "));
        }
    }
    Ok(())
}

fn review(rules: &Rules) -> Result<()> {
    let settings = load::<Tuned>(rules, "backtest")?.settings;
    let known = saved::<Map<[f64; 3]>>(rules, "calls")?.unwrap_or_default();
    let calls = keep_calls(backtest::calls(&load(rules, "history")?, &load(rules, "season")?, rules, &settings)?, &known, &[]);
    Files(vec![("calls", numbers(&calls, "calls")?)]).save(rules)
}

/// Runs a step for the competition that is named, or for all.
fn each(only: Option<&str>, step: fn(&Rules) -> Result<()>) -> Result<()> {
    LEAGUES.into_iter().filter(|r| only.is_none_or(|o| o == r.id)).try_for_each(step)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let second = args.get(1).map(String::as_str);
    match args.first().map(String::as_str) {
        None => update(None, false),
        Some("europe") => match &args[1..] {
            [] => europe::run(None),
            [flag, path] if flag == "--cache" => europe::run(Some(Path::new(path))),
            _ => Err("usage: update europe [--cache FOLDER]".into()),
        },
        Some("--offline") => update(Some(SERIE_A.id), true),
        Some("archive") => archive::import(Path::new(second.ok_or("usage: update archive FOLDER")?)),
        Some("research") => research::run(Path::new(second.ok_or("usage: update research FOLDER")?)),
        Some("backtest") => each(second, tune),
        Some("check") => check(),
        Some("next") => next(),
        Some("calls") => each(second, review),
        Some("forecast") => each(second, recalculate),
        Some("notable") => each(second, replay_notable),
        Some("stats") => statistics(),
        Some("live") => watch(Path::new(second.ok_or("which directory?")?)),
        Some(id) if model::rules::by_id(id).is_some() => update(Some(id), false),
        Some(other) => Err(format!("unknown argument {other}").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::{live::seconds, next_look};
    use serde_json::json;

    #[test]
    fn looks_after_kickoff_then_retries_for_late_results() {
        let kickoff = "2026-12-26T20:00:00Z";
        let start = seconds(kickoff).unwrap();
        let seasons = [json!({"matches": [{"kickoff": kickoff, "homeGoals": null}]})];
        let first = start + 125 * 60;
        assert_eq!(next_look(&seasons, first - 86_401), None);
        assert_eq!(next_look(&seasons, first - 86_400), Some(86_400));
        assert_eq!(next_look(&seasons, start), Some(125 * 60));
        assert_eq!(next_look(&seasons, first - 1), Some(300));
        assert_eq!(next_look(&seasons, first), Some(300));
        assert_eq!(next_look(&seasons, first + 1), Some(1800));
        assert_eq!(next_look(&seasons, start + 8 * 3600 - 1), Some(1800));
        assert_eq!(next_look(&seasons, start + 8 * 3600), None);
    }

    #[test]
    fn looks_at_match_day_slots_and_after_midnight() {
        let day = seconds("2026-12-26T00:00:00Z").unwrap();
        let seasons = [json!({"matches": [{"date": "2026-12-26", "homeGoals": null}]})];
        let mut previous = day;
        for (h, m) in [(14, 30), (16, 30), (18, 45), (20, 15), (22, 15), (23, 15), (24, 15)] {
            let slot = day + h * 3600 + m * 60;
            assert_eq!(next_look(&seasons, previous), Some(slot - previous));
            assert_eq!(next_look(&seasons, slot - 300), Some(300));
            previous = slot - 299;
        }
        assert_eq!(next_look(&seasons, previous), None);
        assert_eq!(next_look(&seasons, day + 25 * 3600), None);
    }

    #[test]
    fn earliest_unplayed_game_across_seasons_wins() {
        let seasons = [
            json!({"matches": [{"date": "2026-12-26", "homeGoals": 0},
                               {"date": "2026-12-27", "homeGoals": null}]}),
            json!({"matches": [{"kickoff": "2026-12-26T14:00:00Z", "homeGoals": null}]}),
        ];
        assert_eq!(next_look(&seasons, seconds("2026-12-26T14:00:00Z").unwrap()), Some(125 * 60));
    }

    #[test]
    fn time_stamps() {
        assert_eq!(super::iso(0), "1970-01-01T00:00:00+00:00");
        assert_eq!(super::iso(1_798_000_000), "2026-12-23T04:26:40+00:00");
    }

    #[test]
    fn calls_stay_as_they_were() {
        let all = |p: f64, ids: &[&str]| ids.iter().map(|id| (id.to_string(), [p, 0.3, 0.7 - p])).collect::<super::Map<_>>();
        let fixture = |id: &str| -> super::Fixture {
            serde_json::from_value(serde_json::json!({"id": id, "pHome": 0.5, "pDraw": 0.3, "pAway": 0.2, "expHome": 1., "expAway": 1., "topScores": []})).unwrap()
        };
        let published = [fixture("A-B"), fixture("C-D")];
        let kept = super::keep_calls(all(0.1, &["A-B", "C-D", "E-F"]), &all(0.6, &["A-B", "X-Y"]), &published);
        let home: Vec<(&str, f64)> = kept.iter().map(|(id, p)| (id.as_str(), p[0])).collect();
        // Saved, published, worked out. A game that no longer counts as played is gone.
        assert_eq!(home, [("A-B", 0.6), ("C-D", 0.5), ("E-F", 0.1)]);
    }

    #[test]
    fn asks_only_around_games() {
        let mut season: super::Season = serde_json::from_slice(include_bytes!("../../../data/serie-a/season.json")).unwrap();
        season.matches.truncate(1);
        season.matches[0].date = "2026-12-23".into();
        season.matches[0].home_goals = None;
        let day = |d: u64| 1_798_000_000 + d * 86_400;
        assert!(super::game_near(&season, day(0)) && super::game_near(&season, day(1)) && !super::game_near(&season, day(3)));
    }

    #[test]
    fn only_old_games_are_overdue() {
        let season = serde_json::json!({"matches": [
            {"date": "2026-12-21", "home": "LAZ", "away": "ROM", "homeGoals": null},
            {"date": "2026-12-21", "home": "INT", "away": "MIL", "homeGoals": 1},
            {"date": "2026-12-22", "home": "NAP", "away": "JUV", "homeGoals": null},
        ]});
        assert_eq!(super::overdue(&season, 1_798_000_000), ["2026-12-21 LAZ-ROM"]);
    }

    #[test]
    fn failed_calculations_are_not_saved() {
        assert_eq!(super::numbers(&[0.5], "x").unwrap(), b"[0.5]\n");
        for bad in [f64::NAN, f64::INFINITY] {
            assert!(super::numbers(&[0.5, bad], "x").is_err());
        }
    }
}
