//! Appearances, squads and scorers from the season articles of clubs in the English Wikipedia.
//! Every article is laid out a little differently, so tables are read by their headings.
use crate::{parse::{Score, pattern}, wikitext::{links, split, templates, without_notes}};
use model::types::{Scorer, Scorers};
use regex::Regex;
use std::{collections::BTreeMap, sync::LazyLock};

pattern!(NUMBER, r"\d+");
pattern!(SPAN, r#"(?i)\b(col|row)span\s*=\s*"?\s*(\d+)"#);
pattern!(GONE, r"(?i)departed|left the club|who left|away on loan|out on loan|loaned out|transferred out|no longer at");
pattern!(MINUTE, r"^\d+(?:\+\d+)?$");
pattern!(RESULT, r"^(\d+)\s*[-–]\s*(\d+)");
pattern!(SECTION, r"(?im)^==+[^=\n]*(statistics|appearances)[^=\n]*==+\s*$");
pattern!(TOP, r"(?im)^==+\s*Top (goal)?scorers\s*==+\s*$");
pattern!(DATE, r"(\d{1,2})\s+([A-Z][a-z]+)\s+(\d{4})");
pattern!(TEMPLATE_DATE, r"\{\{\s*[Ss]tart date\s*\|\s*(\d{4})\s*\|\s*(\d{1,2})\s*\|\s*(\d{1,2})");
pattern!(BREAK, r"(?i)<br\s*/?>|\n");

pub(crate) const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    /// Article title, or the written name of a player without an article.
    pub target: String,
    pub position: Option<&'static str>,
    pub apps: Option<u32>,
    pub goals: Option<u32>,
    pub left: bool,
}

/// What a reader sees of a table cell.
pub(crate) fn visible(cell: &str) -> String {
    let parts = split(cell, "|");
    let text = parts[parts.len() - 1];
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("[[").into_iter().chain(rest.find("{{")).min() {
        out.push_str(&rest[..i]);
        let mut end = i;
        let mut depth = 0;
        for (j, pair) in rest.as_bytes().windows(2).enumerate().skip(i) {
            // "}}}}" closes twice, so overlapping pairs must not count.
            if j < end {
                continue;
            }
            match pair {
                b"[[" | b"{{" => (depth, end) = (depth + 1, j + 2),
                b"]]" | b"}}" => (depth, end) = (depth - 1, j + 2),
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
        let block = &rest[i..end.max(i + 2)];
        if let Some((_, shown)) = links(block).last().filter(|_| block.starts_with("[[")) {
            out.push_str(&visible(shown));
        } else if block.starts_with("{{") {
            let inner = split(block.strip_prefix("{{").and_then(|b| b.strip_suffix("}}")).unwrap_or(""), "|");
            match inner[0].to_lowercase().as_str() {
                "sort" | "nowrap" | "small" | "center" => out.push_str(&visible(inner[inner.len() - 1])),
                "abbr" | "tooltip" => out.push_str(inner.get(1).unwrap_or(&"")),
                _ => {}
            }
        }
        rest = &rest[end.max(i + 2)..];
    }
    out.push_str(rest);
    out.replace("'''", "").replace("''", "").trim().to_string()
}

pub(crate) fn position(cell: &str) -> Option<&'static str> {
    Some(match visible(cell).to_uppercase().split(|c: char| !c.is_ascii_alphabetic()).find(|w| !w.is_empty())? {
        "GK" | "GOALKEEPER" => "GK",
        "DF" | "CB" | "RB" | "LB" | "WB" | "RWB" | "LWB" | "FB" | "DEFENDER" => "DF",
        "MF" | "CM" | "DM" | "AM" | "RM" | "LM" | "MIDFIELDER" => "MF",
        "FW" | "CF" | "ST" | "LW" | "RW" | "SS" | "FORWARD" => "FW",
        _ => return None,
    })
}

/// Article title of the player in a cell.
pub(crate) fn person(cell: &str) -> Option<String> {
    if let Some(t) = templates(cell, "sortname").first() {
        let link = t.args.get(2).filter(|a| !a.is_empty()).copied().unwrap_or(t.get("link"));
        if !link.is_empty() {
            return Some(link.into());
        }
        let name = format!("{} {}", t.args.first()?, t.args.get(1).unwrap_or(&""));
        let dab = t.get("dab");
        return Some(if dab.is_empty() { name.trim().into() } else { format!("{} ({dab})", name.trim()) });
    }
    // A link such as "Captain (association football)" explains a mark next to the name.
    if let Some((target, _)) = links(cell).into_iter().find(|l| !l.0.contains('#') && !["file:", "captain"].iter().any(|s| l.0.to_lowercase().starts_with(s))) {
        return Some(target.replace('_', " "));
    }
    Some(visible(cell)).filter(|n| n.chars().any(char::is_alphabetic))
}

/// "14+2" and "13(3)" are starts and games as a substitute. An empty cell means none.
fn count(cell: &str) -> u32 {
    NUMBER.find_iter(&visible(cell)).filter_map(|n| n.as_str().parse::<u32>().ok()).sum()
}

fn offset(text: &str, part: &str) -> usize {
    (part.as_ptr() as usize).saturating_sub(text.as_ptr() as usize)
}

/// Rows of the templates "Efs player" and "Extended football squad player".
fn from_templates(text: &str, leagues: &[&str]) -> Vec<Person> {
    let heads = ["efs start", "extended football squad start"].iter().flat_map(|n| templates(text, n)).collect::<Vec<_>>();
    let column = heads.iter().find_map(|t| t.args.iter().position(|a| leagues.contains(&visible_link(a).as_str()))).unwrap_or(0);
    let mut out = vec![];
    for t in ["efs player", "efs player2", "extended football squad player"].iter().flat_map(|n| templates(text, n)) {
        let Some(target) = person(t.get("name")) else { continue };
        let numbers = t.args.get(2 * column..2 * column + 2);
        let at = t.args.first().map_or(0, |a| offset(text, a));
        out.push(Person { target, position: position(t.get("pos")), apps: numbers.map(|n| count(n[0])), goals: numbers.map(|n| count(n[1])), left: gone_before(text, at) });
    }
    out
}

fn visible_link(text: &str) -> String {
    links(text).first().map_or_else(|| visible(text), |l| l.1.to_string())
}

/// Whether the row stands below a line such as "Player who departed the club during the season".
fn gone_before(text: &str, at: usize) -> bool {
    let start = text[..at].rfind("\n==").unwrap_or(0);
    GONE.is_match(&text[start..at])
}

#[derive(Clone, Copy)]
pub(crate) struct Cell<'a> {
    pub(crate) raw: &'a str,
    pub(crate) head: bool,
}

impl Cell<'_> {
    pub(crate) fn span(&self, kind: &str) -> usize {
        let parts = split(self.raw, "|");
        if parts.len() < 2 && !self.raw.starts_with("rowspan") {
            return 1;
        }
        SPAN.captures_iter(parts[0]).find(|c| c[1].eq_ignore_ascii_case(kind)).and_then(|c| c[2].parse().ok()).unwrap_or(1)
    }
}

pub(crate) struct Table<'a> {
    pub(crate) caption: &'a str,
    pub(crate) rows: Vec<Vec<Cell<'a>>>,
}

/// Rows of every table, in the order of the text.
pub(crate) fn tables(text: &str) -> Vec<Table<'_>> {
    let (mut done, mut open) = (vec![], Vec::<Table>::new());
    for line in split(text, "\n") {
        if line.starts_with("{|") {
            open.push(Table { caption: "", rows: vec![vec![]] });
        } else if line.starts_with("|}") {
            done.extend(open.pop());
        } else if let Some(table) = open.last_mut() {
            if line.starts_with("|-") {
                table.rows.push(vec![]);
            } else if let Some(caption) = line.strip_prefix("|+") {
                table.caption = caption;
            } else if let Some((head, rest)) = line.strip_prefix('!').map(|r| (true, r)).or_else(|| line.strip_prefix('|').map(|r| (false, r))) {
                let row = table.rows.last_mut().expect("a table starts with a row");
                // "!!" also separates heading cells inside an ordinary row.
                let rest = if head { rest.trim_start_matches('!') } else { rest };
                for part in split(rest, "||").into_iter().flat_map(|p| split(p, "!!")) {
                    row.push(Cell { raw: part, head });
                }
            }
        }
    }
    done
}

/// Expand merged cells so each row can use the same column indices.
pub(crate) fn grid<'a>(rows: &[Vec<Cell<'a>>]) -> Vec<Vec<Option<Cell<'a>>>> {
    let mut grid = vec![Vec::new(); rows.len()];
    for (r, row) in rows.iter().enumerate() {
        let mut x = 0;
        for cell in row {
            while grid[r].get(x).is_some_and(Option::is_some) { x += 1; }
            let width = cell.span("col").clamp(1, 100);
            for line in grid.iter_mut().skip(r).take(cell.span("row").max(1)) {
                line.resize(line.len().max(x + width), None);
                line[x..x + width].fill(Some(*cell));
            }
            x += width;
        }
    }
    grid
}

fn columns(rows: &[Vec<Cell>]) -> Vec<Vec<String>> {
    let mut cols: Vec<Vec<String>> = vec![];
    for row in grid(rows) {
        cols.resize_with(cols.len().max(row.len()), Vec::new);
        for (col, cell) in cols.iter_mut().zip(row) {
            if let Some(cell) = cell {
                let (seen, raw) = (visible(cell.raw), cell.raw.to_lowercase());
                col.push(if raw.contains("goal") && !raw.contains("goalkeep") { format!("{seen}#goals") } else { seen });
            }
        }
    }
    cols
}

fn from_table(text: &str, leagues: &[&str]) -> Vec<Person> {
    for table in tables(text) {
        let rows: Vec<&Vec<Cell>> = table.rows.iter().filter(|r| !r.is_empty()).collect();
        let first = rows.iter().position(|r| !r.iter().all(|c| c.head)).unwrap_or(rows.len());
        let heads: Vec<Vec<Cell>> = rows[..first].iter().map(|r| r.iter().map(|c| Cell { raw: c.raw, head: true }).collect()).collect();
        let columns = columns(&heads);
        let find = |f: &dyn Fn(&str) -> bool| columns.iter().position(|c| c.iter().any(|h| f(h)));
        let league: Vec<usize> = (0..columns.len()).filter(|&i| columns[i].iter().any(|h| leagues.contains(&h.as_str()))).collect();
        let (Some(name), Some(&apps)) = (find(&|h| ["Player", "Name", "Player name"].contains(&h)), league.first()) else { continue };
        let place = find(&|h| h.starts_with("Pos"));
        let goals = league.iter().copied().skip(1).find(|&i| columns[i].iter().any(|h| h.ends_with("#goals")));
        if columns[apps].iter().any(|h| h.ends_with("#goals")) {
            continue;
        }
        let list: Vec<Person> = rows[first..].iter().filter(|r| r.len() > apps.max(name)).filter_map(|r| {
            let cell = |i: usize| r.get(i).map_or("", |c| c.raw);
            Some(Person {
                target: person(cell(name))?,
                position: place.and_then(|i| position(cell(i))),
                apps: Some(count(cell(apps))),
                goals: goals.map(|i| count(cell(i))),
                left: gone_before(text, offset(text, cell(name))),
            })
        }).collect();
        if list.len() >= 11 {
            return list;
        }
    }
    vec![]
}

/// Members of a squad list, without numbers.
fn from_squad(text: &str) -> Vec<Person> {
    let member = |name: &str, pos: &str| Some(Person { target: person(name)?, position: position(pos), ..Person::default() });
    let list: Vec<Person> = [("fs player", "name"), ("football squad player", "name"), ("fs2 player", "name"), ("football squad2 player", "name"), ("fb si player", "p")].iter()
        .flat_map(|(n, field)| templates(text, n).into_iter().filter_map(move |t| member(t.get(field), t.get("pos")))).collect();
    if !list.is_empty() {
        return list;
    }
    // Some articles list the squad in a plain table, with a link in every row.
    tables(text).iter().find_map(|table| {
        let heads = table.rows.iter().find(|r| !r.is_empty())?;
        let find = |start: &str| heads.iter().position(|c| c.head && visible(c.raw).starts_with(start));
        let (name, pos) = (find("Player").or_else(|| find("Name"))?, find("Pos")?);
        let list: Vec<Person> = table.rows.iter().filter(|r| r.len() == heads.len() && r[name].raw.contains("[[") && position(r[pos].raw).is_some())
            .filter_map(|r| member(r[name].raw, r[pos].raw)).collect();
        (list.len() >= 11).then_some(list)
    }).unwrap_or_default()
}

/// Players of a club with their games in the league, each once. Squad lists fill in positions and those without a game.
pub fn players(text: &str, leagues: &[&str]) -> Vec<Person> {
    let text = without_notes(text);
    let mut list = from_templates(&text, leagues);
    if list.iter().all(|p| p.apps.is_none_or(|a| a == 0)) {
        // Squad tables further up may show whole careers, so the statistics section comes first.
        let section = SECTION.find(&text).map_or("", |m| &text[m.start()..]);
        list = from_table(section, leagues);
        if list.is_empty() {
            list = from_table(&text, leagues);
        }
    }
    let mut out: Vec<Person> = vec![];
    for p in list.into_iter().chain(from_squad(&text)) {
        match out.iter_mut().find(|o| o.target == p.target) {
            Some(old) => old.position = old.position.or(p.position),
            None => out.push(p),
        }
    }
    out
}

/// Article titles and goals of the best scorers in the article of a league.
pub fn top_scorers(text: &str) -> BTreeMap<String, u32> {
    let text = without_notes(text);
    let Some(at) = TOP.find(&text) else { return BTreeMap::new() };
    let all = tables(&text[at.end()..]);
    let Some(table) = all.first() else { return BTreeMap::new() };
    let rows = grid(&table.rows.iter().filter(|r| !r.is_empty()).cloned().collect::<Vec<_>>());
    let find = |name: &str| rows.first()?.iter().position(|c| c.is_some_and(|c| visible(c.raw) == name));
    let (Some(player), Some(goals)) = (find("Player"), find("Goals")) else { return BTreeMap::new() };
    rows[1..].iter().filter_map(|r| {
        let (name, goals) = ((*r.get(player)?)?, (*r.get(goals)?)?);
        Some((links(name.raw).first()?.0.to_string(), visible(goals.raw).parse().ok()?))
    }).collect()
}

/// A match as a club's article tells it. The clubs are known from the fixture on that day.
pub struct MatchBox {
    pub date: String,
    pub score: Score,
    pub scorers: Scorers,
}

fn date(text: &str) -> Option<String> {
    if let Some(c) = TEMPLATE_DATE.captures(text) {
        return Some(format!("{}-{:0>2}-{:0>2}", &c[1], &c[2], &c[3]));
    }
    let c = DATE.captures(text)?;
    let month = MONTHS.iter().position(|m| *m == &c[2])? + 1;
    Some(format!("{}-{month:02}-{:0>2}", &c[3], &c[1]))
}

fn goals(text: &str) -> Vec<Scorer> {
    let mut out = vec![];
    for line in BREAK.split(text) {
        let marks = templates(line, "goal");
        if marks.is_empty() {
            continue;
        }
        let name = links(line).first().map(|l| l.0.to_string()).or_else(|| Some(visible(line).trim_matches(['*', ' ']).to_string()).filter(|n| !n.is_empty()));
        let Some(player) = name else { continue };
        for pair in marks.iter().flat_map(|t| t.args.chunks(2)) {
            let minute = pair[0].replace(['\'', '′', ' '], "");
            if MINUTE.is_match(&minute) {
                let note = pair.get(1).unwrap_or(&"").to_lowercase().replace(['.', ' '], "");
                let kind = if note.starts_with("pen") { "penalty" } else if note.starts_with("og") || note.contains("own") { "ownGoal" } else { "goal" };
                out.push(Scorer { player: player.clone(), minute, kind: kind.into() });
            }
        }
    }
    out
}

pub fn match_boxes(text: &str) -> Vec<MatchBox> {
    let text = without_notes(text);
    ["football box collapsible", "football box", "footballbox", "footballbox collapsible"].iter().flat_map(|n| templates(&text, n)).filter_map(|t| {
        let score = visible(t.get("score"));
        let c = RESULT.captures(&score)?;
        Some(MatchBox { date: date(t.get("date"))?, score: (c[1].parse().ok()?, c[2].parse().ok()?), scorers: Scorers { home: goals(t.get("goals1")), away: goals(t.get("goals2")) } })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEAGUE: &[&str] = &["Premier League", "League"];

    fn filler(n: usize, row: impl Fn(usize) -> String) -> String {
        (0..n).map(row).collect()
    }

    #[test]
    fn templates_with_the_league_in_any_column() {
        let text = "== Statistics ==\n{{Efs start|[[2026 Cup|Cup]]|[[2026–27 Premier League|Premier League]]}}\n{{Efs player|no=1|pos=GK|name=[[A Keeper (footballer)|A Keeper]]|3|0|14+2|1}}\n|colspan=14|''Player who departed the club''\n{{Efs player|no=2|pos=DF|name=B Young|0|0|0+1|0}}";
        let p = players(text, LEAGUE);
        assert_eq!(p[0], Person { target: "A Keeper (footballer)".into(), position: Some("GK"), apps: Some(16), goals: Some(1), left: false });
        assert_eq!((p[1].target.as_str(), p[1].apps, p[1].left), ("B Young", Some(1), true));
    }

    #[test]
    fn tables_with_two_heading_rows() {
        let head = "{| class=\"wikitable\"\n|-\n!rowspan=\"2\"|No.\n!rowspan=\"2\"|Pos.\n!rowspan=\"2\"|Name\n!colspan=\"2\"|FA Cup\n!colspan=\"2\"|League\n|-\n!Apps!!Goals!!Apps!!Goals\n";
        let rows = filler(12, |i| format!("|-\n|align=\"left\"|{i}||[[Defender#Centre-back|CB]]||align=\"left\"|{{{{flagicon|ENG}}}} [[Player {i}]]\n|1||0||1{i}(3)||{i}\n"));
        let p = players(&format!("{head}{rows}|}}"), LEAGUE);
        assert_eq!(p[5], Person { target: "Player 5".into(), position: Some("DF"), apps: Some(18), goals: Some(5), left: false });
    }

    #[test]
    fn tables_with_one_column_per_competition_and_empty_cells() {
        let head = "{|\n! colspan=\"5\" | 2026–27 season\n|-\n! Squad<br/>number\n! {{abbr|Pos.|Position}}\n! Player\n! [[2026–27 Premier League|Premier League]]\n! Total\n";
        let rows = filler(11, |i| format!("|-\n| {i}\n| GK\n| data-sort-value=\"x\" | {{{{sortname|Ann|Number{i}|dab=footballer}}}}\n| {} || 0\n", if i == 3 { "" } else { "4+4" }));
        let p = players(&format!("{head}{rows}|}}"), LEAGUE);
        assert_eq!((p[0].target.as_str(), p[0].apps, p[0].goals), ("Ann Number0 (footballer)", Some(8), None));
        assert_eq!(p[3].apps, Some(0));
    }

    #[test]
    fn top_scorers_share_a_rank() {
        let t = top_scorers("===Top goalscorers===\n{| class=\"wikitable\"\n!Rank\n!Player\n!Club\n!Goals\n|-\n|1\n|align=\"left\"|{{flag|BRA}} [[Raphinha]]\n|align=\"left\"|Barcelona\n|24\n|-\n|rowspan=\"2\"|2\n|[[Roberto Fernández (footballer, born 2002)|Roberto Fernández]]\n|Espanyol\n|rowspan=\"2\"|9\n|-\n|[[Adrián Niño]]\n|Málaga\n|}\n===Hat-tricks===");
        assert_eq!(t, BTreeMap::from([("Raphinha".into(), 24), ("Roberto Fernández (footballer, born 2002)".into(), 9), ("Adrián Niño".into(), 9)]));
    }

    #[test]
    fn squads_without_numbers() {
        let rows = filler(12, |i| format!("|-\n|{i}\n|[[Player {i}]] ''([[Captain (association football)|captain]])''\n|[[Defender (association football)#Full-back|RB]]\n"));
        let p = players(&format!("== Squad ==\n{{| class=\"wikitable\"\n! No.\n! Player\n! Position\n|-\n! colspan=\"3\" |Defenders\n{rows}|}}"), LEAGUE);
        assert_eq!((p.len(), p[0].position, p[0].apps), (12, Some("DF"), None));
        let p = players("{{fb si player |n=1 |pos=GK |p=[[Joan Garcia]] |a=69}}", LEAGUE);
        assert_eq!((p[0].target.as_str(), p[0].position, p[0].apps), ("Joan Garcia", Some("GK"), None));
    }

    #[test]
    fn scorers_with_notes() {
        let text = "{{football box collapsible\n| date = 21 November 2026\n| score = 1–4\n| goals1 = \n*[[Emmanuel Emegha|Emegha]] {{goal|25}}\n*[[Some One|One]] {{yel|76}}\n| goals2 = \n*[[Noah Okafor|Okafor]] {{goal|28||59}}\n*[[Dominic Calvert-Lewin|Calvert-Lewin]] {{goal|53|pen.}}\n*[[Own Man|Man]] {{goal|90+1|o.g.}}\n}}";
        let b = &match_boxes(text)[0];
        assert_eq!((b.date.as_str(), b.score, b.scorers.home.len()), ("2026-11-21", (1, 4), 1));
        let kinds: Vec<_> = b.scorers.away.iter().map(|g| (g.player.as_str(), g.minute.as_str(), g.kind.as_str())).collect();
        assert_eq!(kinds, [("Noah Okafor", "28", "goal"), ("Noah Okafor", "59", "goal"), ("Dominic Calvert-Lewin", "53", "penalty"), ("Own Man", "90+1", "ownGoal")]);
    }

    /// Prints what is read from saved articles: `ARTICLES=<folder> cargo test -p update real_articles -- --nocapture`.
    #[test]
    fn real_articles() {
        let Ok(dir) = std::env::var("ARTICLES") else { return };
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| ["club-", "bl-en-", "prior-"].iter().any(|s| p.file_name().unwrap().to_string_lossy().starts_with(s))).collect();
        files.sort();
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            let p = players(&text, &["Premier League", "Bundesliga", "League", "EFL Championship", "Championship", "2. Bundesliga"]);
            let sum = |g: fn(&Person) -> Option<u32>| p.iter().filter_map(g).sum::<u32>();
            if std::env::var("NAMES").is_ok_and(|n| f.to_string_lossy().contains(&n)) {
                println!("{p:#?}");
            }
            println!("{:50} {:3} players {:4} apps {:3} goals {:2} no position {:2} left {:2} boxes", f.file_stem().unwrap().to_string_lossy(), p.len(), sum(|p| p.apps), sum(|p| p.goals), p.iter().filter(|p| p.position.is_none()).count(), p.iter().filter(|p| p.left).count(), match_boxes(&text).len());
        }
    }
}
