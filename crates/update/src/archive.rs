//! Older seasons from openfootball, kept in the history file so that they are fetched only once.
use crate::{Result,clubs,leagues,abroad,fetch,Files,bytes,load};
use model::{fit::day_number,types::ArchiveSeason,rules::{Rules,LEAGUES}};
use std::{path::Path,collections::{BTreeSet,BTreeMap}};
use serde::Deserialize;
#[derive(Deserialize)]
struct Archive { matches: Vec<Fixture> }
#[derive(Deserialize)]
struct Fixture {
    round: Option<String>,
    date: String,
    team1: String,
    team2: String,
    score: Option<Score>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Score { Full([u8; 2]), Parts { ft: Option<[u8; 2]> } }
impl Score {
    fn full(self) -> Option<[u8; 2]> { match self { Self::Full(s) => Some(s), Self::Parts { ft } => ft } }
}
pub(crate) type Rows = BTreeMap<(String, i32, u8), Vec<(i64, String, String, [u8; 2])>>;

fn numbered(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
fn regular(round: &str) -> bool {
    round.trim_start_matches("Regular, ").strip_prefix("Matchday ").is_some_and(numbered)
        || round.strip_suffix(". Round").is_some_and(numbered)
}

fn club(country: &str, raw: &str) -> String {
    let name = match raw {
        "Bayer Leverkusen" => "Bayer 04 Leverkusen",
        "Bayern München" => "FC Bayern München",
        "Bor. Mönchengladbach" => "Borussia Mönchengladbach",
        "VfL Bochum" => "VfL Bochum 1848",
        "Werder Bremen" => "SV Werder Bremen",
        "1899 Hoffenheim" => "TSG 1899 Hoffenheim",
        "SpVgg Greuther Fürth" => "SpVgg Greuther Fürth 1903",
        "FC St. Pauli" => "FC St. Pauli 1910",
        "AC Cesena" => "Cesena FC",
        "AS Avellino" => "US Avellino",
        "Atalanta" => "Atalanta BC",
        "Bologna FC" => "Bologna FC 1909",
        "AC Pisa" | "Pisa SC" => "AC Pisa 1909",
        "AS Bari" | "FC Bari 1908" => "SSC Bari",
        "Ascoli Picchio FC" => "Ascoli Calcio",
        "Como Calcio" => "Como 1907",
        "Hellas Verona" => "Hellas Verona FC",
        "Inter" => "FC Internazionale Milano",
        "Juventus" => "Juventus FC",
        "Lazio Roma" => "SS Lazio",
        "Parma FC" => "Parma Calcio 1913",
        "Reggina Calcio" => "Reggina 1914",
        "Sampdoria" => "UC Sampdoria",
        "Sassuolo Calcio" => "US Sassuolo Calcio",
        "US Palermo" => "Palermo FC",
        "Vicenza Calcio" => "L.R. Vicenza Virtus",
        "Atlético Madrid" => "Club Atlético de Madrid",
        "CD Alavés" => "Deportivo Alavés",
        "Deportivo La Coruña" => "RC Deportivo La Coruña",
        "Espanyol Barcelona" => "RCD Espanyol de Barcelona",
        "RC Celta" => "RC Celta de Vigo",
        "Rayo Vallecano" => "Rayo Vallecano de Madrid",
        "Real Betis" => "Real Betis Balompié",
        "Real Madrid" => "Real Madrid CF",
        "Real Sociedad" => "Real Sociedad de Fútbol",
        "Real Valladolid" => "Real Valladolid CF",
        "Racing Santander" => "Real Racing Club de Santander",
        s => s,
    };
    if country == "it" {
        return clubs::club_id(name).unwrap_or(name).into();
    }
    let league = match country { "en" => &leagues::ENGLAND, "de" => &leagues::GERMANY, _ => &leagues::SPAIN };
    if country == "en" {
        let stem = name.trim_end_matches(" AFC").trim_end_matches(" FC");
        for spelling in [name.to_owned(), stem.to_owned(), format!("{stem} FC"), format!("{stem} AFC")] {
            if let Some(id) = league.past_id(&spelling) { return id.into(); }
        }
        return stem.into();
    }
    league.past_id(name).unwrap_or(name).into()
}

pub(crate) fn archive(folder: &Path) -> Result<Rows> {
    let mut rows = Rows::new();
    let mut files = std::fs::read_dir(folder)?.collect::<std::io::Result<Vec<_>>>()?;
    files.sort_by_key(|f| f.file_name());
    for file in files {
        let path = file.path();
        let Some((season, feed)) = path.file_stem().and_then(|s| s.to_str()).and_then(|s| s.split_once('_')) else { continue };
        let Some((country, tier)) = feed.split_once('.') else { continue };
        if !["it","en","de"].contains(&country) || !["1","2"].contains(&tier) { continue; }
        rows.insert((country.into(), season.get(..4).ok_or("invalid season")?.parse()?, tier.parse()?), parse(season,country,tier,&std::fs::read(path.clone())?)?);
    }
    Ok(rows)
}

fn parse(season:&str,country:&str,tier:&str,bytes:&[u8])->Result<Vec<(i64,String,String,[u8;2])>> {
    let feed=format!("{country}.{tier}");
        let archive: Archive = serde_json::from_slice(bytes)?;
        let mut clubs = BTreeSet::new();
        let mut pairs = BTreeSet::new();
        let mut output = vec![];
        for m in archive.matches {
            if !regular(m.round.as_deref().unwrap_or("")) { continue; }
            let (h, a) = (club(country, &m.team1), club(country, &m.team2));
            if h == a || !pairs.insert((h.clone(), a.clone())) {
                return Err(format!("{season} {feed}: repeated or invalid fixture {h} - {a}").into());
            }
            clubs.extend([h.clone(), a.clone()]);
            if let Some(score) = m.score.and_then(Score::full) {
                output.push((day_number(&m.date), h, a, score));
            }
        }
        let n = match (country, tier, &season[..4]) {
            ("de", _, _) => 18,
            ("en", "2", _) => 24,
            ("it", "2", y) if y < "2018" => 22,
            ("it", "2", "2018") => 19,
            _ => 20,
        };
        if clubs.len() != n || pairs.len() != n * (n-1) {
            return Err(format!("{season} {feed}: {} clubs, {} fixtures, expected {n} and {}",clubs.len(),pairs.len(),n*(n-1)).into());
        }
        eprintln!("{season} {feed}: {n} clubs, {} fixtures, {} results", pairs.len(), output.len());
    Ok(output)
}

fn country(rules:&Rules)->&'static str {
    match rules.id {"serie-a"=>"it","premier-league"=>"en","bundesliga"=>"de","la-liga"=>"es",_=>unreachable!()}
}

/// The older first-division seasons, fetched once and then kept in the history file.
pub fn complete(rules:&Rules, mut kept:Vec<ArchiveSeason>, folder:Option<&Path>, online:bool)->Result<Vec<ArchiveSeason>> {
    let country=country(rules);
    let first=match country {"it"=>2013,"es"=>2012,_=>2010};
    for year in first..2021 {
        if kept.iter().any(|s|s.year==year) {continue;}
        let (season,feed)=(format!("{year}-{:02}",(year+1)%100),format!("{country}.1"));
        let raw=if let Some(dir)=folder {std::fs::read(dir.join(format!("{season}_{feed}.json")))?}
            else if online {serde_json::to_vec(&fetch::Web::new().json(&abroad::past_url(&season,&feed),&[])?)?}
            else {continue};
        let games=parse(&season,country,"1",&raw)?.into_iter().map(|(d,h,a,[x,y])|(d,h,a,x,y)).collect();
        kept.push(ArchiveSeason {year,games});
    }
    kept.sort_by_key(|s|s.year);
    Ok(kept)
}

pub fn import(folder:&Path)->Result<()> {
    for rules in LEAGUES {
        let mut doc:serde_json::Value=load(rules,"history")?;
        doc["archive"]=serde_json::to_value(complete(rules,vec![],Some(folder),false)?)?;
        Files(vec![("history",bytes(&doc)?)]).save(rules)?;
    }
    Ok(())
}
