//! Club identities across the fixture feed and both Wikipedias.
use crate::Result;

pub struct Club {
    pub id: &'static str,
    pub name: &'static str,
    /// Title of the Italian article, without the season.
    pub page: &'static str,
    feed: &'static str,
    pub colors: [&'static str; 2],
}

const fn club(id: &'static str, name: &'static str, page: &'static str, feed: &'static str, colors: [&'static str; 2]) -> Club {
    Club { id, name, page, feed, colors }
}

pub const CLUBS: [Club; 20] = [
    club("ATA", "Atalanta", "Atalanta Bergamasca Calcio", "Atalanta BC", ["#0057B8", "#101820"]),
    club("BOL", "Bologna", "Bologna Football Club 1909", "Bologna FC 1909", ["#A21C26", "#182B49"]),
    club("CAG", "Cagliari", "Cagliari Calcio", "Cagliari Calcio", ["#A41E35", "#142A46"]),
    club("COM", "Como", "Como 1907", "Como 1907", ["#0055A4", "#FFFFFF"]),
    club("FIO", "Fiorentina", "ACF Fiorentina", "ACF Fiorentina", ["#482C83", "#FFFFFF"]),
    club("FRO", "Frosinone", "Frosinone Calcio", "Frosinone Calcio", ["#FFDD00", "#005CA9"]),
    club("GEN", "Genoa", "Genoa Cricket and Football Club", "Genoa CFC", ["#A71930", "#002D62"]),
    club("INT", "Inter", "Football Club Internazionale Milano", "FC Internazionale Milano", ["#0068A8", "#000000"]),
    club("JUV", "Juventus", "Juventus Football Club", "Juventus FC", ["#000000", "#FFFFFF"]),
    club("LAZ", "Lazio", "Società Sportiva Lazio", "SS Lazio", ["#87D8F7", "#FFFFFF"]),
    club("LEC", "Lecce", "Unione Sportiva Lecce", "US Lecce", ["#FFD100", "#C8102E"]),
    club("MIL", "Milan", "Associazione Calcio Milan", "AC Milan", ["#FB090B", "#000000"]),
    club("MON", "Monza", "Associazione Calcio Monza", "AC Monza", ["#E31B23", "#FFFFFF"]),
    club("NAP", "Napoli", "Società Sportiva Calcio Napoli", "SSC Napoli", ["#008FD7", "#FFFFFF"]),
    club("PAR", "Parma", "Parma Calcio 1913", "Parma Calcio 1913", ["#FFDB00", "#003DA5"]),
    club("ROM", "Roma", "Associazione Sportiva Roma", "AS Roma", ["#8E1F2F", "#F0BC42"]),
    club("SAS", "Sassuolo", "Unione Sportiva Sassuolo Calcio", "US Sassuolo Calcio", ["#00A650", "#000000"]),
    club("TOR", "Torino", "Torino Football Club", "Torino FC", ["#81212B", "#FFFFFF"]),
    club("UDI", "Udinese", "Udinese Calcio", "Udinese Calcio", ["#000000", "#FFFFFF"]),
    club("VEN", "Venezia", "Venezia Football Club", "Venezia FC", ["#F58220", "#008754"]),
];

/// Last season's Serie A clubs that went down.
const RELEGATED: [(&str, &str); 3] = [("CRE", "Unione Sportiva Cremonese"), ("VER", "Hellas Verona Football Club"), ("PIS", "Pisa Sporting Club")];

/// Other names used by the fixture feed for this and past seasons.
const ALIASES: [(&str, &[&str]); 25] = [
    ("EMP", &["Empoli FC"]),
    ("SAM", &["UC Sampdoria", "Sampdoria"]),
    ("SPE", &["Spezia Calcio"]),
    ("SAL", &["US Salernitana 1919"]),
    ("VER", &["Hellas Verona FC"]),
    ("CRE", &["US Cremonese"]),
    ("PIS", &["AC Pisa 1909", "Pisa SC"]),
    ("SAS", &["Sassuolo Calcio"]),
    ("REG", &["AC Reggiana 1919"]),
    ("CIT", &["AS Cittadella"]),
    ("BRE", &["Brescia Calcio"]),
    ("CAR", &["Carrarese Calcio"]),
    ("CES", &["Cesena FC"]),
    ("COS", &["Cosenza Calcio"]),
    ("SUD", &["FC Südtirol"]),
    ("JST", &["Juve Stabia"]),
    ("MAN", &["Mantova 1911 SSD"]),
    ("MOD", &["Modena FC"]),
    ("PAL", &["Palermo FC"]),
    ("BAR", &["SSC Bari"]),
    ("CTZ", &["US Catanzaro"]),
    ("PAD", &["Calcio Padova"]),
    ("PES", &["Delfino Pescara"]),
    ("AVE", &["US Avellino"]),
    ("ENT", &["Virtus Entella"]),
];

/// This season's clubs and article titles.
pub fn current_pages() -> Vec<(&'static str, String)> {
    CLUBS.iter().map(|c| (c.id, format!("{} 2026-2027", c.page))).collect()
}

/// Last season's articles of every club whose players may still matter.
pub fn prior_pages() -> Vec<(&'static str, String)> {
    CLUBS.iter().map(|c| (c.id, c.page)).chain(RELEGATED).map(|(id, page)| (id, format!("{page} 2025-2026"))).collect()
}

pub fn in_season(id: &str) -> bool {
    CLUBS.iter().any(|c| c.id == id)
}

pub fn club_id(name: &str) -> Result<&'static str> {
    let name = name.trim();
    let own = CLUBS.iter().find(|c| [c.id, c.name, c.page, c.feed].contains(&name)).map(|c| c.id);
    own.or_else(|| RELEGATED.iter().find(|r| r.1 == name).map(|r| r.0))
        .or_else(|| ALIASES.iter().find(|a| a.1.contains(&name)).map(|a| a.0))
        .ok_or_else(|| format!("Unknown club '{name}'").into())
}
