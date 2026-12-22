//! Updates the data files the website is built from.
//!   cargo run --release -p update                 live sources
//!   cargo run --release -p update -- --offline    saved sample in .cache/raw
//!   cargo run --release -p update -- backtest     repeats the tuning and the accuracy checks
//!   cargo run --release -p update -- forecast     the forecast again from the saved data
//!   cargo run --release -p update -- stats        statistics of finished games, needs HIGHLIGHTLY_KEY
//!   cargo run --release -p update -- live DIR     watches the games of today, DIR is a clone with the branch `live`
mod backtest;
mod clubs;
mod extras;
mod fetch;
mod live;
mod parse;
mod season;
mod squads;
mod wikitext;

use model::{fit::Settings, forecast, players, rules::SERIE_A, site::Extras, types::Season};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{fs, path::Path, time::SystemTime};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const DATA: &str = "data";

fn load<T: DeserializeOwned>(name: &str) -> Result<T> {
    let path = format!("{DATA}/{name}.json");
    parse_json(&fs::read(&path).map_err(|e| format!("{path}: {e}"))?, name)
}

/// None if there is no such file yet. A broken one is an error, because later checks compare with it.
fn saved<T: DeserializeOwned>(name: &str) -> Result<Option<T>> {
    if Path::new(DATA).join(format!("{name}.json")).exists() { load(name).map(Some) } else { Ok(None) }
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
    fn changed(&self) -> bool {
        self.0.iter().any(|(name, new)| fs::read(format!("{DATA}/{name}.json")).ok().as_ref() != Some(new))
    }

    fn save(mut self) -> Result<()> {
        // The season goes last. Until then the next update starts from the old one.
        self.0.sort_by_key(|f| f.0 == "season");
        fs::create_dir_all(DATA)?;
        let paths = |name: &str| (format!("{DATA}/{name}.json.new"), format!("{DATA}/{name}.json"));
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

fn update(offline: bool) -> Result<()> {
    let web = fetch::Web::new();
    let inputs = fetch::load(&web, offline.then_some(Path::new(".cache/raw")))?;
    let first = !Path::new(DATA).join("season.json").exists();
    let previous = if first { season::Previous::default() } else {
        let old: Season = load("season")?;
        season::Previous { players: saved("players")?.unwrap_or_default(), played: old.matches.into_iter().filter(|m| m.score().is_some()).map(|m| m.id).collect() }
    };
    let mut docs = season::documents(&inputs, &previous)?;

    let old: Option<Extras> = saved("extras")?;
    let kept = old.as_ref().map(bytes).transpose()?;
    let extra = match extras::build((!offline).then_some(&web), &inputs.pages, &docs.players.players, old.map(|e| e.careers).unwrap_or_default()) {
        Ok(new) => bytes(&new)?,
        Err(e) => {
            println!("::warning::Kept previous transfers and careers: {e}");
            kept.ok_or(e)?
        }
    };

    docs.season.generated_at = if first { None } else { load::<Stamp>("season")?.generated_at };
    let collect = |docs: &season::Documents| -> Result<Files> {
        Ok(Files(vec![("season", bytes(&docs.season)?), ("players", bytes(&docs.players)?), ("history", bytes(&docs.history)?), ("validation", bytes(&docs.validation)?), ("extras", extra.clone())]))
    };
    let mut files = collect(&docs)?;
    let changed = files.changed();
    if changed {
        docs.season.generated_at = Some(iso(SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_secs()));
        files = collect(&docs)?;
    }
    let [(_, season), (_, squads), (_, history), ..] = &files.0[..] else { unreachable!("five files") };
    let season: Season = parse_json(season, "season")?;
    let tuned: Tuned = load("backtest")?;
    let (f, cv) = forecast::forecast(&parse_json(history, "history")?, &season, &SERIE_A, &tuned.settings, forecast::DRAWS)?;
    let p = players::project(&parse_json(squads, "players")?, &season, &f.matchups, &cv);
    files.0.extend([("forecast", numbers(&f, "forecast")?), ("projections", numbers(&p, "projections")?)]);
    files.save()?;
    println!("{} matches played, {} warnings. {}", f.based_on_matches, docs.validation.warnings.len(), if changed { "The data has changed." } else { "Nothing new." });
    Ok(())
}

fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn statistics() -> Result<()> {
    let Some(mut api) = live::Api::new() else {
        println!("No key, no statistics.");
        return Ok(());
    };
    let season: Season = load("season")?;
    let played: Vec<(String, String)> = season.matches.into_iter().filter(|m| m.score().is_some()).map(|m| (m.date, m.id)).collect();
    let mut all: model::live::Statistics = saved("statistics")?.unwrap_or_default();
    let added = live::complete(&mut api, &mut all, &played, now())?;
    println!("{added} games added, {} of {} have statistics, {} requests left.", all.games.len(), played.len(), api.left);
    Files(vec![("statistics", numbers(&all, "statistics")?)]).save()
}

fn watch(dir: &Path) -> Result<()> {
    let Some(mut api) = live::Api::new() else {
        println!("No key, no live scores.");
        return Ok(());
    };
    let old = fs::read(dir.join("live.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
    live::watch(&mut api, old, &now, &std::thread::sleep, &|l| live::publish(dir, l))
}

/// The forecast again from the saved data, after a change to the model.
fn recalculate() -> Result<()> {
    let (season, tuned): (Season, Tuned) = (load("season")?, load("backtest")?);
    let (f, cv) = forecast::forecast(&load("history")?, &season, &SERIE_A, &tuned.settings, forecast::DRAWS)?;
    let p = players::project(&load("players")?, &season, &f.matchups, &cv);
    Files(vec![("forecast", numbers(&f, "forecast")?), ("projections", numbers(&p, "projections")?)]).save()
}

fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        None => update(false),
        Some("--offline") => update(true),
        Some("backtest") => {
            let result = backtest::run(&load("history")?, &load("season")?, &load("players")?, &SERIE_A)?;
            Files(vec![("backtest", bytes(&result)?)]).save()
        }
        Some("forecast") => recalculate(),
        Some("stats") => statistics(),
        Some("live") => watch(Path::new(&std::env::args().nth(2).ok_or("which directory?")?)),
        Some(other) => Err(format!("unknown argument {other}").into()),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn time_stamps() {
        assert_eq!(super::iso(0), "1970-01-01T00:00:00+00:00");
        assert_eq!(super::iso(1_798_000_000), "2026-12-23T04:26:40+00:00");
    }

    #[test]
    fn failed_calculations_are_not_saved() {
        assert_eq!(super::numbers(&[0.5], "x").unwrap(), b"[0.5]\n");
        for bad in [f64::NAN, f64::INFINITY] {
            assert!(super::numbers(&[0.5, bad], "x").is_err());
        }
    }
}
