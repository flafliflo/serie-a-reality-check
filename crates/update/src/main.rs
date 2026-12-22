//! Updates the data files the website is built from.
use model::{fit::Settings, forecast, players, types::*};
use serde::{Serialize, de::DeserializeOwned};
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn read<T: DeserializeOwned>(dir: &Path, name: &str) -> Result<T> {
    let path = dir.join(format!("{name}.json"));
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?)
}

fn write<T: Serialize>(dir: &Path, name: &str, value: &T) -> Result<()> {
    std::fs::write(dir.join(format!("{name}.json")), serde_json::to_vec(value)?)?;
    Ok(())
}

#[derive(serde::Deserialize)]
struct Backtest {
    settings: Settings,
}

fn main() -> Result<()> {
    let out = std::env::args().nth(1).unwrap_or_else(|| "data".into());
    let (data, out) = (Path::new("data"), Path::new(&out));
    let season: Season = read(data, "season")?;
    let cfg: Backtest = read(data, "backtest")?;
    let (f, cv) = forecast::forecast(&read(data, "history")?, &season, &cfg.settings, forecast::DRAWS)?;
    let p = players::project(&read(data, "players")?, &season, &f.matchups, &cv);
    write(out, "forecast", &f)?;
    write(out, "projections", &p)
}
