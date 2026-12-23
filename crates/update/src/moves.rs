//! Senior transfers and career histories in the English Wikipedia.
use crate::{Result, english::{grid, person, position, tables, visible, MONTHS}, extras::{match_players, title_of}, fetch::{self, Page, Web}, leagues::League, parse::pattern, squads::Row, wikitext::{links, split, templates, without_notes}};
use model::{players::plain, site::{Career, Currency, Extras, Spell, Transfer, TransferKind}, types::Map};
use regex::Regex;
use std::{collections::{BTreeMap, BTreeSet}, fs, path::Path, sync::LazyLock};

pattern!(HEADING, r"(?m)^(={2,6})\s*([^=\n]+?)\s*=+[ \t\r]*$");
pattern!(YOUTH, r"(?i)\bacademy|development squad|under[- ]?(?:23|21|19|18)|\bu[- ]?(?:23|21|19|18)|second team|reserve team|\bb team|\bII\b");
pattern!(AMOUNT, r"(?i)(£|€)\s*([0-9]+(?:,[0-9]{3})*(?:\.[0-9]+)?)\s*(million|m\b|k\b|thousand)?");
pattern!(NUM_DATE, r"\b\d{4}[-|](\d{1,2})[-|]\d{1,2}\b");
pattern!(MARKS, r"(?i)<[^>]*>|&nbsp;");
pattern!(COMPETITION_SUFFIX, r"(?i)\s+\((?:[^()]*\b(?:league|liga|ligue|lig|bundesliga|eredivisie|championship)\b[^()]*|Serie [ABC])\)$");
type Move = (String, Transfer);

fn summary_label(label: &str) -> bool {
    ["total", "totals", "overall"].iter().any(|s| label.eq_ignore_ascii_case(s))
}

fn money(cell: &str, main: Currency) -> (Option<f64>, Currency) {
    let raw = split(cell, "|").pop().unwrap_or("").replace("&nbsp;", " ");
    let shown = visible(&raw).to_lowercase();
    if shown.contains("undisclosed") { return (None, main); }
    if shown.starts_with("free") { return (Some(0.), main); }
    // An abbreviation can give an equivalent in its tooltip. Prefer the local amount.
    let base = raw.split('+').next().unwrap_or(&raw);
    let mut values = AMOUNT.captures_iter(base).filter_map(|c| {
        let currency = if &c[1] == "£" { Currency::GBP } else { Currency::EUR };
        let amount: f64 = c[2].replace(',', "").parse().ok()?;
        let scale = match c.get(3).map(|m| m.as_str().to_ascii_lowercase()).as_deref() {
            Some("m" | "million") => 1., Some("k" | "thousand") => 0.001, _ => 0.000001,
        };
        Some((Some((amount * scale * 1000.).round() / 1000.), currency))
    });
    let first = values.next().unwrap_or((None, main));
    if first.1 == main { first } else { values.find(|v| v.1 == main).unwrap_or(first) }
}

fn window(date: &str, fallback: &'static str) -> &'static str {
    let date = split(date, "|").pop().unwrap_or("");
    let month = date.split(|c: char| !c.is_ascii_alphabetic()).find_map(|word| {
        MONTHS.iter().position(|m| word.len() >= 3 && m.to_lowercase().starts_with(&word.to_lowercase())).map(|n| n + 1)
    }).or_else(|| NUM_DATE.captures(date)?[1].parse().ok());
    match month { Some(6..=9) => "summer", Some(12 | 1 | 2) => "winter", Some(_) => "outside", None => fallback }
}

fn table_moves(body: &str, team: &str, main: Currency, heading: &str, direction: &str, season: &'static str, out: &mut Vec<Move>) {
    for table in tables(body) {
        if YOUTH.is_match(&visible(table.caption)) { continue; }
        let rows: Vec<_> = table.rows.into_iter().filter(|r| !r.is_empty()).collect();
        let mut headers = Vec::new();
        let mut youth = false;
        for (original, row) in rows.iter().zip(grid(&rows)) {
            if original.len() == 1 && original[0].span("col") > 1 {
                youth = YOUTH.is_match(&visible(original[0].raw));
                continue;
            }
            if original.iter().all(|c| c.head) {
                let names: Vec<_> = row.iter().map(|c| c.map_or(String::new(), |c| visible(c.raw).to_lowercase())).collect();
                if names.iter().any(|n| matches!(n.as_str(), "name" | "player" | "player name")) { headers = names; continue; }
            }
            if youth || headers.is_empty() { continue; }
            let cell = |names: &[&str]| headers.iter().position(|h| names.contains(&h.as_str())).and_then(|i| row.get(i)?.as_ref()).map_or("", |c| c.raw);
            let first = original.iter().map(|c| visible(c.raw)).find(|s| !s.is_empty());
            let player = cell(&["player", "name", "player name"]);
            if first.as_deref().is_some_and(summary_label) || (summary_label(&visible(player)) && links(player).is_empty()) { continue; }
            let Some(target) = person(player) else { continue };
            let club = cell(&["from", "to", "club", "transferred from", "transferred to", "loaned from", "loaned to", "subsequent club", "destination", "previous club", "new club"]);
            let club = COMPETITION_SUFFIX.replace(&visible(club), "").into_owned();
            let fee = cell(&["fee", "transfer fee", "loan fee"]);
            let terms = format!("{} {}", visible(fee), visible(cell(&["type", "deal"]))).to_lowercase();
            let mode = format!("{heading} {terms}");
            let (mut fee, currency) = money(fee, main);
            if mode.split_whitespace().any(|w| w == "free") && fee.is_none() { fee = Some(0.); }
            use TransferKind::*;
            let kind = if ["swap", "exchange"].iter().any(|s| terms.contains(s)) {
                fee = None;
                Permanent
            } else if terms.contains("promoted") { Promoted }
                else if terms.contains("demoted") { Demoted }
                else if mode.contains("return") || mode.contains("end of loan") || mode.contains("loan end") || mode.contains("loan expired") || mode.contains("recall") { LoanEnd }
                else if ["released", "end of contract", "contract terminated", "contract termination", "retired"].iter().any(|s| mode.contains(s)) { Released }
                else if mode.contains("loan") { if mode.contains("obligation") { LoanObligation } else if mode.contains("option") { LoanOption } else { Loan } }
                else if mode.contains("free") { Free }
                else if fee.is_some() || ["transfer", "permanent", "undisclosed"].iter().any(|s| terms.contains(s)) { Permanent }
                else { Other };
            out.push((target.clone(), Transfer { team: team.into(), direction: direction.into(), window: window(cell(&["date", "date from", "date signed", "join date", "transfer date"]), season).into(),
                position: position(cell(&["pos.", "pos", "position"])).unwrap_or("").into(), name: plain(&target).into(),
                club: (!club.is_empty() && !matches!(club.as_str(), "—" | "–" | "-")).then_some(club), kind, fee, currency, player: None }));
        }
    }
}

fn article(text: &str, team: &str, main: Currency) -> (bool, Vec<Move>) {
    let mut text = without_notes(text);
    // Explanatory footnotes often quote a different date or a rumoured price.
    let notes: BTreeSet<_> = crate::wikitext::blocks(&text, "{{").into_iter()
        .filter(|b| b.split('|').next().is_some_and(|n| n.trim().eq_ignore_ascii_case("efn")))
        .map(|b| format!("{{{{{b}}}}}")).collect();
    for note in notes { text = text.replace(&note, ""); }
    let headings: Vec<_> = HEADING.captures_iter(&text).collect();
    let (mut stack, mut moves, mut loans) = (Vec::<(usize, String)>::new(), vec![], vec![]);
    let mut section = false;
    for (i, h) in headings.iter().enumerate() {
        let level = h[1].len();
        stack.retain(|s| s.0 < level);
        let head = h[2].trim().to_lowercase();
        stack.push((level, head.clone()));
        let body = &text[h.get(0).unwrap().end()..headings.get(i + 1).map_or(text.len(), |c| c.get(0).unwrap().start())];
        let market = stack.iter().any(|(_, h)| h.contains("transfer") || h == "transactions");
        if !market {
            if head == "out on loan" {
                for t in templates(body, "fs player") {
                    let Some(name) = person(t.get("name")) else { continue };
                    loans.push((name.clone(), Transfer { team: team.into(), direction: "out".into(), window: "summer".into(),
                        position: position(t.get("pos")).unwrap_or("").into(), name: plain(&name).into(), club: links(t.get("other")).first().map(|l| visible(l.1)),
                        kind: TransferKind::Loan, fee: None, currency: main, player: None }));
                }
            }
            continue;
        }
        section |= level == 2 || head.starts_with("transfers ");
        if stack.iter().any(|(_, h)| YOUTH.is_match(h) || h.starts_with("new contract") || h.contains("overall transfer")) { continue; }
        let Some((_, movement)) = stack.iter().rev().find(|(_, h)| h.split_whitespace().any(|w| matches!(w, "in" | "out" | "released" | "return"))) else { continue };
        let direction = if movement.contains("out") || movement.contains("released") { "out" } else { "in" };
        let season = if stack.iter().any(|(_, h)| h.contains("winter")) { "winter" } else { "summer" };
        table_moves(body, team, main, movement, direction, season, &mut moves);
    }
    if !section && !loans.is_empty() { (true, loans) } else { (section, moves) }
}

fn birth(raw: &str) -> Option<String> {
    for name in ["birth date and age", "birth date", "dob", "birth-date and age", "birth based on age as of date"] {
        for t in templates(raw, name) {
            // Age at a reference date cannot establish an exact birthday.
            if name == "birth based on age as of date" {
                let age: u32 = t.args.first()?.parse().ok()?;
                let year: u32 = t.args.get(1)?.parse().ok()?;
                let last = year.checked_sub(age).filter(|y| *y >= 1000)?;
                return Some(if t.args.get(2) == Some(&"12") && t.args.get(3) == Some(&"31") { last.to_string() } else { format!("{}–{last}", last - 1) });
            }
            if let [y, m, d, ..] = t.args.as_slice() {
                let (y, m, d): (u32, u32, u32) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
                if y >= 1000 && (1..=12).contains(&m) && (1..=31).contains(&d) { return Some(format!("{y:04}-{m:02}-{d:02}")); }
            }
        }
    }
    None
}

fn career(text: &str) -> Option<Career> {
    let text = without_notes(text);
    let info = templates(&text, "Infobox football biography").pop()?;
    let mut indices: Vec<usize> = info.fields.iter().filter_map(|(k, _)| k.strip_prefix("years")?.parse().ok()).collect();
    indices.sort_unstable();
    let clubs: Vec<_> = indices.into_iter().filter_map(|i| {
        let get = |field: &str| info.get(&format!("{field}{i}"));
        let years = visible(get("years")).replace("&ndash;", "-").replace(['–', '—', '−'], "-");
        let label = visible(get("clubs")).replace("&rarr;", "→");
        let loan = label.contains('→') || label.to_lowercase().contains("(loan)");
        let club = MARKS.replace_all(&label, "").replace('→', "").replace("(loan)", "").trim().to_string();
        if years.is_empty() || club.is_empty() { return None; }
        Some(Spell { now: years.ends_with('-'), years, club, loan, apps: visible(get("caps")).parse().ok(), goals: visible(get("goals")).parse().ok(), conceded: None })
    }).collect();
    (!clubs.is_empty()).then(|| Career { born: birth(info.get("birth_date")), clubs })
}

fn transfers(league: &League, pages: &[Page], players: &[Row]) -> Result<Vec<Transfer>> {
    let (mut moves, mut sections, mut sparse) = (vec![], 0, 0);
    for (team, _, title) in league.articles().into_iter().filter(|a| a.1) {
        let p = pages.iter().find(|p| p.title == title).ok_or_else(|| format!("Missing {title}"))?;
        let (section, rows) = article(&p.text, team, Currency::for_league(league.rules.id));
        if section { sections += 1; sparse += usize::from(rows.len() < 5); }
        moves.extend(rows);
    }
    if sections == 0 || sparse * 3 > sections { return Err(format!("Too few transfers in {sparse} of {sections} sections").into()); }
    Ok(match_players(moves, players))
}

pub fn build(web: &Web, league: &League, cache: Option<&Path>, pages: &[Page], players: &[Row], old: usize) -> Result<Extras> {
    let transfers = transfers(league, pages, players)?;
    let path = cache.map(|c| c.join(format!("{}-biographies.json", league.rules.id)));
    let cached = path.as_ref().filter(|p| p.exists());
    let texts: BTreeMap<String, String> = if let Some(path) = cached {
        serde_json::from_slice(&fs::read(path)?)?
    } else {
        let titles: BTreeSet<_> = players.iter().map(title_of).collect();
        fetch::biographies(web, fetch::EN, &titles.into_iter().collect::<Vec<_>>())?
    };
    let careers: Map<_> = players.iter().filter_map(|p| Some((p.id.clone(), career(texts.get(&title_of(p))?)?))).collect();
    if careers.is_empty() || careers.len() * 10 < old * 8 { return Err(format!("Only {} careers read, {old} before", careers.len()).into()); }
    if cached.is_none() && let Some(path) = path { fs::write(path, serde_json::to_vec(&texts)?)?; }
    Ok(Extras { transfers, careers })
}

#[cfg(test)]
mod tests {
    use super::*;
    use TransferKind::*;

    #[test]
    fn season_table_layouts() {
        let cases = [
            ("===Transfers in===", "! Date !! {{abbr|No.|Squad number}} !! {{abbr|Pos.|Position}} !! Player !! Transferred from !! {{abbr|Transfer fee|Initial fee plus add-ons}}",
             "! colspan=6 | First team\n|-\n| 1 Jul 2026 || 5 || DF || {{flagg|cxxlo|ECU}} [[Piero Hincapié]] || [[Bayer 04 Leverkusen|Bayer Leverkusen]] || {{abbr|£34.5m|€40.0m}}\n|-\n! colspan=6 | Academy\n|-\n| 1 Jul 2026 || 2 || DF || Academy player || Academy || Free",
             "Piero Hincapié", Permanent, Some(34.5), "summer"),
            ("== Transfers ==\n=== In ===", "!No. !! Pos. !! Player !! Transferred from\n!!scope=col|Fee\n!Date",
             "|16 || {{sort|4|FW}} || {{sort|Duranville, Julien|{{flagicon|BEL}} [[Julien Duranville]]}} || [[FC Basel|Basel]] || rowspan=2|Loan return || rowspan=2|{{dts|1 July 2026}}\n|-\n|37 || FW || [[Cole Campbell]] || Hoffenheim",
             "Julien Duranville", LoanEnd, None, "summer"),
            ("== Transfers ==\n===In===", "!Date !! Pos. !! Player !! From !! Type !! Fee",
             "|30 March 2026 || [[Midfielder|MF]] || {{flagicon|AUT}} [[Matteo Silvio Marić|Matteo Marić]] || [[FC Red Bull Salzburg|Red Bull Salzburg]] || Transfer || Undisclosed",
             "Matteo Silvio Marić", Permanent, None, "outside"),
            ("==Transfers==\n===Loaned return===\n====Summer====", "!Date !! Pos. !! Player !! From !! Ref.",
             "!colspan=6|[[Chelsea F.C.|First team]]\n|-\n|28 August 2026 || [[Winger (association football)|RW]] || {{flagicon|ECU}} [[Kendry Páez]] || [[Club Atlético River Plate|River Plate]] ||",
             "Kendry Páez", LoanEnd, None, "summer"),
            ("== Transactions ==\n===Transfers in===", "! Date !! {{tooltip|Pos.|Playing position}} !! Nat. !! Name !! Club !! Fee",
             "|7 May 2026 || FW || {{flagicon|HAI}} || [[Kenny Quetant]] || [[Le Havre AC|Le Havre]] || Transfer",
             "Kenny Quetant", Permanent, None, "outside"),
        ];
        for (heading, headers, rows, name, kind, fee, season) in cases {
            let text = format!("{heading}\n{{|\n{headers}\n|-\n{rows}\n|}}");
            let (_, result) = article(&text, "team", Currency::GBP);
            assert_eq!(result.len(), if name == "Julien Duranville" { 2 } else { 1 }, "{name}");
            let m = &result[0].1;
            assert_eq!((&m.name[..], m.fee, &m.window[..]), (name, fee, season));
            assert!(result.iter().all(|(_, m)| m.kind == kind));
        }
    }

    #[test]
    fn summary_rows_and_club_labels() {
        let text = "==Transfers==
===In===
{|
!Date !! Player !! From !! Fee
|-
|July || [[Player A]] || [[Rotherham United F.C.|{{nowrap|Rotherham United}}]] || Free
|-
|July || [[Player B]] || {{flagicon|ENG}} [[Newcastle United F.C.|Newcastle United]] ([[2026–27 Premier League|Premier League]]) || Undisclosed
|-
|July || [[Player C]] || [[Club (city)]] || Undisclosed
|-
! colspan=3 | Total
! {{ntsh|}} £450,800,000
|-
| || Totals || — || £14m
|-
| Overall || [[Player D]] || — || £2m
|-
|July || Overall || — || £4m
|}";
        let (_, moves) = article(text, "MCI", Currency::GBP);
        let rows: Vec<_> = moves.iter().map(|(n, m)| (n.as_str(), m.club.as_deref())).collect();
        assert_eq!(rows, [("Player A", Some("Rotherham United")), ("Player B", Some("Newcastle United")), ("Player C", Some("Club (city)"))]);
    }

    #[test]
    fn swaps_squad_changes_and_terminations() {
        let text = "==Transfers==
===In===
{|
!Player !! Club !! Type !! Fee
|-
|[[Brennan Johnson]] || Crystal Palace || || Swap Deal
|-
|[[Dwight McNeil]] || Everton || Part-exchange || £1m
|-
|[[Player A]] || Other club || Exchange || —
|-
|{{sortname|Luca|Vozar}} || Schalke 04 U19 || Promoted || —
|}
===Out===
{|
!Player !! Club !! Type !! Fee
|-
|{{sortname|Tomáš|Kalas}} || [[FC Schalke 04 II|Schalke 04 II]] || Demoted || —
|-
|[[Hannes Heilmair]] || Unattached || colspan=2|Contract termination
|-
|[[Player B]] || Unknown || — || —
|}";
        let (_, moves) = article(text, "team", Currency::EUR);
        let expected = [Permanent, Permanent, Permanent, Promoted, Demoted, Released, Other];
        assert_eq!(moves.len(), expected.len());
        for ((name, m), kind) in moves.iter().zip(expected) {
            assert!(m.kind == kind && m.fee.is_none(), "{name}");
        }
    }

    #[test]
    fn career_years_with_minus_and_unknown_start() {
        let c = career("{{Infobox football biography|years1=−2020|clubs1=Club A|years2=2020−2021|clubs2=Club B|years3=2021−|clubs3=Club C}}").unwrap();
        let years: Vec<_> = c.clubs.iter().map(|s| (s.years.as_str(), s.now)).collect();
        assert_eq!(years, [("-2020", false), ("2020-2021", false), ("2021-", true)]);
    }

    #[test]
    fn youth_tables_and_contracts() {
        let text = "==Transfers==
===In===
{|
|+ Under-19s
!Player !! Fee
|-
| [[Academy player]] || £5m
|}
===New contracts===
{|
!Player !! Fee
|-
| [[Senior player]] || Free
|}";
        assert!(article(text, "team", Currency::GBP).1.is_empty());
    }

    #[test]
    fn currencies_and_base_fees() {
        use Currency::*;
        for (raw, main, amount, currency) in [
            ("£81,400,000", GBP, Some(81.4), GBP), ("€100,000", EUR, Some(0.1), EUR), ("£1,234,567", GBP, Some(1.235), GBP),
            ("€10,000,000", GBP, Some(10.), EUR), ("£25.5m", EUR, Some(25.5), GBP),
            ("€8.5 million + add-ons", EUR, Some(8.5), EUR), ("Free", GBP, Some(0.), GBP),
            ("Undisclosed", EUR, None, EUR), ("25 million", GBP, None, GBP), ("€8m + £1m", GBP, Some(8.), EUR),
            ("{{abbr|£34.5m|€40.0m}}", EUR, Some(40.), EUR)
        ] { assert_eq!(money(raw, main), (amount, currency)); }
    }

    #[test]
    fn senior_goalkeeper_career() {
        let c = career("{{Infobox football biography|birth_date={{birth date and age|df=y|1999|1|14}}
|youthclubs1=Academy|years1=2018–2020|clubs1=→ [[Chelsea F.C.|Chelsea]] (loan)|caps1=10|goals1=1
|years2=2020–|clubs2=[[FC Basel|Basel]]|caps2=0|goals2=0|nationalyears1=2019–|nationalteam1=England}}").unwrap();
        assert_eq!(c.born.as_deref(), Some("1999-01-14"));
        assert_eq!(c.clubs.len(), 2);
        let loan = &c.clubs[0];
        assert!(loan.loan && !loan.now && c.clubs[1].now);
        assert_eq!((&loan.club[..], loan.apps, loan.goals, loan.conceded), ("Chelsea", Some(10), Some(1), None));
        assert!(career("{{Infobox person|name=X}}").is_none());
        assert_eq!(birth("{{birth based on age as of date|20|2020|6|1}}").as_deref(), Some("1999–2000"));
        assert_eq!(birth("{{dob|1999|01|14}}").as_deref(), Some("1999-01-14"));
    }

    #[test]
    fn serie_a_bytes() {
        let raw = include_bytes!("../../../data/serie-a/extras.json");
        let extras: Extras = serde_json::from_slice(raw).unwrap();
        assert!(crate::bytes(&extras).unwrap() == raw);
    }

    #[test]
    #[ignore = "requires SOURCE_CACHE with both leagues' saved pages"]
    fn saved_articles() -> Result<()> {
        let cache = std::env::var("SOURCE_CACHE")?;
        for league in crate::leagues::ALL {
            let id = league.rules.id;
            let json: Vec<serde_json::Value> = serde_json::from_slice(&fs::read(Path::new(&cache).join(format!("{id}-pages.json")))?)?;
            let pages = json.into_iter().map(|p| Page { title: p["title"].as_str().unwrap().into(), text: p["text"].as_str().unwrap().into(), timestamp: None }).collect::<Vec<_>>();
            let players: crate::season::PlayersFile = serde_json::from_slice(&fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../data/{id}/players.json")))?)?;
            let moves = transfers(league, &pages, &players.players)?;
            for c in league.clubs {
                let list: Vec<_> = moves.iter().filter(|m| m.team == c.id).collect();
                println!("{} | {} | {} | {} | {}", c.name, list.len(), list.iter().filter(|m| m.fee.is_some()).count(), list.iter().filter(|m| m.kind != Other).count(), list.iter().filter(|m| m.player.is_some()).count());
                assert!(!list.is_empty(), "{}", c.name);
            }
        }
        Ok(())
    }
}
