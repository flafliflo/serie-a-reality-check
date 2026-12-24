//! What people can subscribe to: a calendar per club and a feed per language.
use super::{BASE, LANGUAGES, League, ORIGIN, Writer, escape};
use model::site::SiteMatch;
use std::{collections::BTreeMap, fs, io, path::Path};

/// Text as RFC 5545 wants it.
fn calendar_text(value: &str) -> String {
    value.replace('\\', "\\\\").replace("\r\n", "\n").replace(['\r', '\n'], "\\n").replace(',', "\\,").replace(';', "\\;")
}

/// Adds a line and folds it at 75 bytes. The space that starts a continued line counts too.
fn line(out: &mut String, value: &str) {
    let mut bytes = 0;
    for c in value.chars() {
        if bytes + c.len_utf8() > 75 {
            out.push_str("\r\n ");
            bytes = 1;
        }
        out.push(c);
        bytes += c.len_utf8();
    }
    out.push_str("\r\n");
}

/// "2027-01-02T19:45:00.000Z" as "20270102T194500Z". All times in the data are UTC.
fn utc(value: &str) -> String {
    let date = value.get(..10).unwrap_or(value).replace('-', "");
    let time = value.get(11..19).unwrap_or("00:00:00").replace(':', "");
    format!("{date}T{time}Z")
}

/// Two hours from the kick-off, or the whole day while the time is not known.
fn start(out: &mut String, date: &str, kickoff: Option<&str>) {
    if let Some(k) = kickoff {
        line(out, &format!("DTSTART:{}", utc(k)));
        line(out, "DURATION:PT2H");
    } else {
        line(out, &format!("DTSTART;VALUE=DATE:{}", date.replace('-', "")));
    }
}

/// Every game a club still has to play.
fn calendar(w: &Writer, id: &str) -> String {
    let site = &w.l.site;
    let mut out = String::new();
    for property in ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Calciometro//Fixtures//EN", "CALSCALE:GREGORIAN"] {
        line(&mut out, property);
    }
    line(&mut out, &format!("X-WR-CALNAME:{}", calendar_text(w.name(id))));
    let stamp = utc(&site.updated);
    for m in site.matches.iter().filter(|m| m.score.is_none() && (m.home == id || m.away == id)) {
        line(&mut out, "BEGIN:VEVENT");
        line(&mut out, &format!("UID:{}-{}-{}@calciometro", site.competition, site.season, m.id));
        line(&mut out, &format!("DTSTAMP:{stamp}"));
        start(&mut out, &m.date, m.kickoff.as_deref());
        line(&mut out, &format!("SUMMARY:{}", calendar_text(&w.pair(m))));
        line(&mut out, &format!("URL:{ORIGIN}{}", w.url("match", &m.id)));
        line(&mut out, "END:VEVENT");
    }
    line(&mut out, "END:VCALENDAR");
    out
}

/// "2026-12-24" as "Thu, 24 Dec 2026 00:00:00 +0000".
fn pub_date(iso: &str) -> Option<String> {
    let [y, m, d]: [usize; 3] = [iso.get(..4)?.parse().ok()?, iso.get(5..7)?.parse().ok()?, iso.get(8..10)?.parse().ok()?];
    let month = m.checked_sub(1)?;
    let name = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].get(month)?;
    // January and February count to the year before, so that the leap day comes last.
    let year = y.checked_sub(usize::from(m < 3))?;
    let offset = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][month];
    let day = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][(year + year / 4 - year / 100 + year / 400 + offset + d) % 7];
    Some(format!("{day}, {d:02} {name} {y:04} 00:00:00 +0000"))
}

/// The last five finished matchdays of a league with their dates.
fn items(w: &Writer) -> Vec<(String, String)> {
    let mut rounds = BTreeMap::<usize, Vec<&SiteMatch>>::new();
    for m in &w.l.site.matches {
        rounds.entry(m.matchday).or_default().push(m);
    }
    let (lang, league) = (w.lang, w.l.rules.name);
    let mut items: Vec<(String, String)> = rounds.into_iter().filter(|(_, games)| games.iter().all(|m| m.score.is_some())).filter_map(|(k, mut games)| {
        games.sort_by_key(|m| (&m.date, &m.id));
        let date = &games.last()?.date;
        let published = pub_date(date)?;
        let (hits, n) = model::record::calls(games.iter().copied());
        let title = say!(lang, "{league}, matchday {k}: {hits} of {n} right", "{league}, {k}. Spieltag: {hits} von {n} richtig", "{league}, {k}ª giornata: {hits} su {n} giuste");
        let results = games.iter().filter_map(|m| {
            let (a, b) = m.score?;
            let call = match model::record::right(m) {
                Some(true) => say!(lang, "model right", "Modell richtig", "modello corretto"),
                Some(false) => say!(lang, "model wrong", "Modell falsch", "modello errato"),
                None => say!(lang, "no forecast", "keine Prognose", "nessuna previsione"),
            };
            Some(format!("{} {a}:{b} ({call})", w.pair(m)))
        }).collect::<Vec<_>>().join(", ");
        let url = escape(&format!("{ORIGIN}{}", w.url("matches", "")));
        let id = escape(&format!("{}-{}-{k}-{}", w.l.rules.id, w.l.site.season, LANGUAGES[lang]));
        Some((date.clone(), format!("<item><title>{}</title><description>{}</description><link>{url}</link><guid isPermaLink=\"false\">{id}</guid><pubDate>{published}</pubDate></item>\n", escape(&title), escape(&results))))
    }).collect();
    items.sort_by(|a, b| b.0.cmp(&a.0));
    items.truncate(5);
    items
}

pub fn write_subscriptions(dist: &Path, leagues: &[League]) -> io::Result<()> {
    for (lang, code) in LANGUAGES.iter().enumerate() {
        let mut recent = vec![];
        for l in leagues {
            let writer = Writer { l, lang };
            let dir = dist.join("calendar").join(code).join(l.rules.id);
            fs::create_dir_all(&dir)?;
            for t in &l.site.teams {
                fs::write(dir.join(format!("{}.ics", l.slugs.of(&t.id))), calendar(&writer, &t.id))?;
            }
            recent.extend(items(&writer));
        }
        recent.sort_by(|a, b| b.0.cmp(&a.0));
        let body: String = recent.into_iter().map(|(_, item)| item).collect();
        let about = say!(lang, "Results of every matchday and how often the model was right.", "Resultate jedes Spieltags und wie oft das Modell richtig lag.", "I risultati di ogni giornata e quante volte il modello ha visto giusto.");
        let xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\"><channel><title>Calciometro</title><link>{ORIGIN}{BASE}{code}/</link><description>{about}</description><language>{code}</language>\n{body}</channel></rss>\n");
        fs::create_dir_all(dist.join(code))?;
        fs::write(dist.join(code).join("feed.xml"), xml)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_text_and_folds_between_characters() {
        assert_eq!(calendar_text("a\\b,c;d\r\ne\nf"), "a\\\\b\\,c\\;d\\ne\\nf");
        let original = format!("{}⚽{}", "a".repeat(74), "è".repeat(50));
        let mut folded = String::new();
        line(&mut folded, &original);
        assert!(folded.split("\r\n").count() > 2 && folded.split("\r\n").all(|s| s.len() <= 75));
        assert_eq!(folded.trim_end_matches("\r\n").replace("\r\n ", ""), original);
    }

    #[test]
    fn a_game_takes_two_hours_or_the_whole_day() {
        let mut out = String::new();
        start(&mut out, "2027-01-01", Some("2027-01-01T23:30:00.000Z"));
        assert_eq!(out, "DTSTART:20270101T233000Z\r\nDURATION:PT2H\r\n");
        out.clear();
        start(&mut out, "2027-01-01", None);
        assert_eq!(out, "DTSTART;VALUE=DATE:20270101\r\n");
    }

    #[test]
    fn the_feed_has_plain_text_and_english_dates() {
        assert_eq!(escape("A & <B> \""), "A &amp; &lt;B&gt; &quot;");
        assert_eq!(pub_date("2024-02-29").unwrap(), "Thu, 29 Feb 2024 00:00:00 +0000");
        assert_eq!(pub_date("2026-12-24").unwrap(), "Thu, 24 Dec 2026 00:00:00 +0000");
        assert_eq!(pub_date("2027-01-02").unwrap(), "Sat, 02 Jan 2027 00:00:00 +0000");
        assert!(pub_date("soon").is_none());
    }
}
