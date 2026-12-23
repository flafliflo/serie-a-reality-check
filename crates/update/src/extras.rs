//! Transfers and careers. They are additions to the site, so a failure keeps the last good file.
use crate::{Result, clubs::{CLUBS, current_pages}, fetch::{Page, Web, biographies}, parse::{italian_date, pattern}, squads::Row, wikitext::{blocks, links, split, templates, without_notes}};
use model::{players::{key, plain}, site::{Career, Extras, Spell, Transfer, TransferKind}, types::Map};
use regex::Regex;
use std::{collections::{BTreeSet, HashMap}, sync::LazyLock};

pattern!(MONEY, r"(?i)(\d+(?:[.,]\d+)?)\s*(?:milion[ei]|mln|mio|M)\b\.?\s*(?:di\s+)?(?:€|euro)");
pattern!(TEAM, r"(?i)^(?:Calcio|Naz|NazU)\s+(.+)$");
pattern!(MARKUP, r"<[^>]+>|'{2,}|→|&nbsp;");
pattern!(START, r"(?m)^==\s*Calciomercato\s*==");
pattern!(END, r"(?m)^==[^=]");
pattern!(ROW, r"\n\|-[^\n]*");
pattern!(NUMBER, r"\d+");
pattern!(OPEN_END, r"\d\s*[-–]\s*$");
pattern!(YEAR, r"^\d{4}");

/// Readable text of a club or player cell.
fn clean(raw: &str) -> String {
    let text = without_notes(raw);
    let mut out = text.clone();
    for body in blocks(&text, "{{") {
        let name = split(body, "|")[0];
        out = out.replace(&format!("{{{{{body}}}}}"), TEAM.captures(name).map_or("", |c| c.get(1).expect("one group").as_str()));
    }
    let text = out.clone();
    for body in blocks(&text, "[[") {
        let low = body.to_lowercase();
        let shown = if low.starts_with("file:") || low.starts_with("immagine:") { "" } else { split(body, "|").pop().unwrap_or("") };
        out = out.replace(&format!("[[{body}]]"), shown);
    }
    let plain = MARKUP.replace_all(&out, " ");
    plain.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches([' ', '-', '–']).into()
}

fn kind_of(mode: &str) -> TransferKind {
    let m = mode.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| m.contains(w));
    if has(&["fine prestito", "rientro"]) {
        TransferKind::LoanEnd
    } else if has(&["svincolat", "scadenza", "fine contratto", "parametro zero"]) {
        TransferKind::Free
    } else if has(&["risoluzione", "rescissione", "ritir"]) {
        TransferKind::Released
    } else if has(&["riscatt", "opzione"]) && has(&["esercitat"]) || m.starts_with("riscatt") {
        TransferKind::Bought
    } else if has(&["prestito"]) {
        if has(&["obbligo"]) { TransferKind::LoanObligation } else if has(&["diritto", "opzione"]) { TransferKind::LoanOption } else { TransferKind::Loan }
    } else if has(&["obbligo"]) {
        TransferKind::Bought
    } else if has(&["definitiv", "acquist", "cession"]) {
        TransferKind::Permanent
    } else {
        TransferKind::Other
    }
}

/// Moves of one club article, each with the player's article title.
fn transfers(text: &str, team: &str) -> Vec<(String, Transfer)> {
    let text = without_notes(text);
    let Some(start) = START.find(&text) else { return vec![] };
    let rest = &text[start.end()..];
    let section = &rest[..END.find(rest).map_or(rest.len(), |m| m.start())];
    let (mut rows, mut window, mut direction) = (vec![], "summer", None);
    // A header row sets the direction, a heading sets the window, any other row is one move.
    for chunk in ROW.split(section) {
        let body: Vec<&str> = chunk.lines().filter(|l| !["!", "=", "{|", "|}", "{{colonne", "{{Colonne"].iter().any(|s| l.starts_with(s))).collect();
        let body = format!("\n{}", body.join("\n")).replace("\n|", "||");
        let cells: Vec<&str> = split(&body, "||").into_iter().map(|c| c.trim_matches(['|', ' ', '\n'])).skip_while(|c| !["P", "D", "C", "A"].contains(c)).collect();
        if let (Some(direction), [role, name, club, mode, ..]) = (direction, &cells[..]) {
            let shown = clean(name);
            if !shown.is_empty() {
                let target = links(name).first().map_or(shown, |l| l.0.into());
                let mode = clean(mode);
                let fee = match MONEY.captures(&mode) {
                    Some(c) => c[1].replace(',', ".").parse().ok(),
                    None => mode.to_lowercase().contains("gratuit").then_some(0.),
                };
                let club = clean(club);
                let t = Transfer {
                    team: team.into(),
                    direction: String::from(direction),
                    window: window.into(),
                    position: match *role { "P" => "GK", "D" => "DF", "C" => "MF", _ => "FW" }.into(),
                    name: plain(&target).into(),
                    club: (!club.is_empty()).then_some(club),
                    kind: kind_of(&mode),
                    currency: Default::default(),
                    fee,
                    player: None,
                };
                rows.push((target, t));
            }
        }
        // Headings after the last row of a table belong to the next one.
        for line in chunk.lines() {
            let low = line.to_lowercase();
            if line.starts_with("===") {
                window = if low.contains("invernale") { "winter" } else if low.contains("estiva") { "summer" } else { "outside" };
            } else if line.starts_with('!') {
                direction = if low.contains("acquist") { Some("in") } else if low.contains("cession") { Some("out") } else { direction };
            }
        }
    }
    rows
}

fn total(raw: &str) -> Option<u32> {
    NUMBER.find_iter(raw).filter_map(|m| m.as_str().parse::<u32>().ok()).reduce(|a, b| a + b)
}

/// Birth date and senior clubs from the infobox.
fn career(text: &str) -> Option<Career> {
    let text = without_notes(text);
    let sheets = templates(&text, "Sportivo");
    let born = templates(&text, "Bio").first().and_then(|b| italian_date(b.get("giornomesenascita"), b.get("annonascita")));
    let mut clubs = vec![];
    for table in templates(sheets.first()?.get("squadre"), "Carriera sportivo") {
        if table.args.len() % 3 != 0 {
            return None;
        }
        for row in table.args.chunks(3) {
            let (years, club) = (clean(row[0]).replace('–', "-"), clean(row[1]));
            if !YEAR.is_match(&years) || club.is_empty() {
                continue;
            }
            let (apps, goals) = row[2].split_once('(').unwrap_or((row[2], ""));
            // A negative number counts the goals a goalkeeper let in.
            let keeper = goals.contains(['-', '−']);
            clubs.push(Spell { years, now: OPEN_END.is_match(row[0].trim()), club, loan: row[1].contains('→'), apps: total(apps), goals: total(goals).filter(|_| !keeper), conceded: total(goals).filter(|_| keeper) });
        }
    }
    (!clubs.is_empty()).then_some(Career { born, clubs })
}

pub(crate) fn title_of(p: &Row) -> String {
    p.squad_target.clone().unwrap_or_else(|| p.id.split_once(':').map_or("", |i| i.1).replace('_', " "))
}

pub(crate) fn match_players(moves: Vec<(String, Transfer)>, players: &[Row]) -> Vec<Transfer> {
    let (mut own, mut anywhere) = (HashMap::new(), HashMap::new());
    for p in players {
        for name in [&title_of(p), &p.name] {
            own.entry((&p.team_id[..], key(name))).or_insert(&p.id);
        }
        if p.apps.is_some_and(|a| a > 0) && !p.left_club {
            anywhere.entry(key(&title_of(p))).or_insert(&p.id);
        }
    }
    moves.into_iter().map(|(target, mut m)| {
        let here = |name: &str| own.get(&(&m.team[..], key(name)));
        let found = if m.direction == "in" { here(&target).or_else(|| here(&m.name)) } else { anywhere.get(&key(&target)) };
        m.player = found.map(|id| id.to_string());
        m
    }).collect()
}

/// Without `web` the careers of the old file stay.
pub fn build(web: Option<&Web>, pages: &[Page], players: &[Row], old: Map<Career>) -> Result<Extras> {
    let mut moves = vec![];
    for (id, title) in current_pages() {
        moves.extend(pages.iter().filter(|p| p.title == title).flat_map(|p| transfers(&p.text, id)));
    }
    if CLUBS.iter().filter(|c| moves.iter().filter(|m| m.1.team == c.id).count() < 5).count() > 3 {
        return Err("Too few transfers in more than three articles".into());
    }
    let transfers = match_players(moves, players);
    let careers = match web {
        None => old,
        Some(web) => {
            let titles: BTreeSet<String> = players.iter().map(title_of).collect();
            let texts = biographies(web, crate::fetch::IT, &titles.into_iter().collect::<Vec<_>>())?;
            let read: Map<Career> = players.iter().filter_map(|p| Some((p.id.clone(), career(texts.get(&title_of(p))?)?))).collect();
            if read.len() * 10 < old.len() * 8 {
                return Err(format!("Only {} careers read, {} before", read.len(), old.len()).into());
            }
            read
        }
    };
    Ok(Extras { transfers, careers })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_rows() {
        let text = r#"== Calciomercato ==
=== Sessione estiva ''(dal 1/7 al 1/9)'' ===
{| class="wikitable"
! colspan="4" | Acquisti
|-
! R.
! Nome
|-
| A || [[Mario Rossi (calciatore 2000)|Rossi]] || {{Calcio Porto|N}} || ''definitivo'' (25,5 milioni € + 2 milioni € bonus)<ref>x</ref>
|-
|| D || Luca Bianchi || || ''svincolato''
|-
|C
|[[Ugo Verdi]]
|[[Unione Sportiva Lecce|Lecce]]
|''prestito con diritto di riscatto'' (3 mln €)
|}
{| class="wikitable"
! colspan="4" | Cessioni
|-
| P || [[Aldo Neri]] || {{Calcio Pisa|N}} || ''fine prestito''
|}
=== Sessione invernale ===
{|
! colspan="4" | Acquisti
|-
| A || [[Ivo Blu]] || {{Calcio Bari|N}} || ''riscatto prestito''
|}
== Risultati ==
| A || [[No]] || x || ''definitivo''"#;
        let rows = transfers(text, "ROM");
        let seen: Vec<_> = rows.iter().map(|(t, r)| (&t[..], &r.name[..], r.club.as_deref(), r.kind, r.fee, &r.direction[..], &r.window[..])).collect();
        use TransferKind::*;
        assert!(seen == [
            ("Mario Rossi (calciatore 2000)", "Mario Rossi", Some("Porto"), Permanent, Some(25.5), "in", "summer"),
            ("Luca Bianchi", "Luca Bianchi", None, Free, None, "in", "summer"),
            ("Ugo Verdi", "Ugo Verdi", Some("Lecce"), LoanOption, Some(3.), "in", "summer"),
            ("Aldo Neri", "Aldo Neri", Some("Pisa"), LoanEnd, None, "out", "summer"),
            ("Ivo Blu", "Ivo Blu", Some("Bari"), Bought, None, "in", "winter"),
        ]);
    }

    #[test]
    fn career_box() {
        let text = "{{Sportivo|Nome=X|Squadre={{Carriera sportivo|sport=calcio
|2014-2015|→ Elche<ref>In prestito</ref>|31+2 (3+1)
|2018-|{{Calcio Atalanta|N}}|277 (-50)}}
|SquadreNazionali={{Carriera sportivo|2014-|Croazia|94 (12)}}}}{{Bio|GiornoMeseNascita=9 febbraio|AnnoNascita=1995}}";
        let c = career(text).unwrap();
        assert_eq!(c.born.as_deref(), Some("1995-02-09"));
        let seen: Vec<_> = c.clubs.iter().map(|c| (&c.club[..], c.loan, c.now, c.apps, c.goals, c.conceded)).collect();
        assert_eq!(seen, [("Elche", true, false, Some(33), Some(4), None), ("Atalanta", false, true, Some(277), None, Some(50))]);
        assert!(career("nothing").is_none());
    }
}
