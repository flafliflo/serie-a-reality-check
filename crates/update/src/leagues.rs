//! The clubs of the leagues that are read from the English Wikipedia, with matches from OpenLigaDB or `spain.rs`.
use model::rules::{BUNDESLIGA, LA_LIGA, PREMIER_LEAGUE, Rules};

pub struct Club {
    /// Unique across all competitions, because crests and stadiums share one folder.
    pub id: &'static str,
    pub name: &'static str,
    /// Number of the club at OpenLigaDB.
    pub number: u64,
    /// The season article is "2026–27 {page} season".
    pub page: &'static str,
    /// Name in the results of past seasons at openfootball.
    pub past: &'static str,
    pub colors: [&'static str; 2],
}

pub struct League {
    pub rules: &'static Rules,
    /// Name at OpenLigaDB, if it has the league, and at openfootball.
    pub feed: Option<&'static str>,
    pub past: &'static str,
    /// Headings of the league in tables of players.
    pub columns: &'static [&'static str],
    /// The division below, for last season's games of promoted clubs.
    pub below: (&'static str, &'static [&'static str]),
    pub below_past: &'static str,
    pub clubs: &'static [Club],
    /// Clubs of past seasons: id, name at openfootball and article, if last season's players may still matter.
    pub former: &'static [(&'static str, &'static str, Option<&'static str>)],
    /// Number at Highlightly. The free plan has too few requests for every league.
    pub live: Option<&'static str>,
    /// Clubs without a table of appearances. Theirs are counted from line-ups.
    pub counted: &'static [&'static str],
    /// Main articles with a squad list, for clubs whose season article has none.
    pub squads: &'static [(&'static str, &'static str)],
}

const fn club(id: &'static str, name: &'static str, number: u64, page: &'static str, past: &'static str, colors: [&'static str; 2]) -> Club {
    Club { id, name, number, page, past, colors }
}

pub const ENGLAND: League = League {
    rules: &PREMIER_LEAGUE,
    feed: Some("pl"),
    past: "en.1",
    columns: &["Premier League", "League"],
    below: ("Championship", &["EFL Championship", "Championship", "League"]),
    below_past: "en.2",
    clubs: &[
        club("ARS", "Arsenal", 2617, "Arsenal F.C.", "Arsenal FC", ["#EF0107", "#FFFFFF"]),
        club("AVL", "Aston Villa", 438, "Aston Villa F.C.", "Aston Villa FC", ["#670E36", "#95BFE5"]),
        club("BOU", "Bournemouth", 2942, "AFC Bournemouth", "AFC Bournemouth", ["#DA291C", "#000000"]),
        club("BRF", "Brentford", 5967, "Brentford F.C.", "Brentford FC", ["#E30613", "#FFFFFF"]),
        club("BHA", "Brighton", 8790, "Brighton & Hove Albion F.C.", "Brighton & Hove Albion FC", ["#0057B8", "#FFFFFF"]),
        club("CHE", "Chelsea", 364, "Chelsea F.C.", "Chelsea FC", ["#034694", "#FFFFFF"]),
        club("COV", "Coventry", 8795, "Coventry City F.C.", "Coventry City FC", ["#59CBE8", "#041E42"]),
        club("CRY", "Crystal Palace", 2489, "Crystal Palace F.C.", "Crystal Palace FC", ["#1B458F", "#C4122E"]),
        club("EVE", "Everton", 541, "Everton F.C.", "Everton FC", ["#003399", "#FFFFFF"]),
        club("FUL", "Fulham", 549, "Fulham F.C.", "Fulham FC", ["#000000", "#FFFFFF"]),
        club("HUL", "Hull City", 8791, "Hull City A.F.C.", "Hull City AFC", ["#F5971D", "#000000"]),
        club("IPS", "Ipswich", 8796, "Ipswich Town F.C.", "Ipswich Town FC", ["#3A64A3", "#FFFFFF"]),
        club("LEE", "Leeds", 8792, "Leeds United F.C.", "Leeds United FC", ["#1D428A", "#FFCD00"]),
        club("LIV", "Liverpool", 370, "Liverpool F.C.", "Liverpool FC", ["#C8102E", "#FFFFFF"]),
        club("MCI", "Manchester City", 4244, "Manchester City F.C.", "Manchester City FC", ["#6CABDD", "#1C2C5B"]),
        club("MUN", "Manchester United", 2556, "Manchester United F.C.", "Manchester United FC", ["#DA291C", "#FBE122"]),
        club("NEW", "Newcastle", 1075, "Newcastle United F.C.", "Newcastle United FC", ["#241F20", "#FFFFFF"]),
        club("NFO", "Nottingham Forest", 8793, "Nottingham Forest F.C.", "Nottingham Forest FC", ["#DD0000", "#FFFFFF"]),
        club("SUN", "Sunderland", 8794, "Sunderland A.F.C.", "Sunderland AFC", ["#EB172B", "#FFFFFF"]),
        club("TOT", "Tottenham", 452, "Tottenham Hotspur F.C.", "Tottenham Hotspur FC", ["#132257", "#FFFFFF"]),
    ],
    former: &[
        ("BUR", "Burnley FC", Some("Burnley F.C.")),
        ("WHU", "West Ham United FC", Some("West Ham United F.C.")),
        ("WOL", "Wolverhampton Wanderers FC", Some("Wolverhampton Wanderers F.C.")),
        ("LEI", "Leicester City FC", None),
        ("LUT", "Luton Town FC", None),
        ("NOR", "Norwich City FC", None),
        ("SHU", "Sheffield United FC", None),
        ("SOU", "Southampton FC", None),
        ("WAT", "Watford FC", None),
    ],
    live: Some("33973"),
    counted: &[],
    squads: &[],
};

pub const GERMANY: League = League {
    rules: &BUNDESLIGA,
    feed: Some("bl1"),
    past: "de.1",
    columns: &["Bundesliga", "League"],
    below: ("2. Bundesliga", &["2. Bundesliga", "League"]),
    below_past: "de.2",
    clubs: &[
        club("FCB", "Bayern München", 40, "FC Bayern Munich", "FC Bayern München", ["#DC052D", "#FFFFFF"]),
        club("BVB", "Dortmund", 7, "Borussia Dortmund", "Borussia Dortmund", ["#FDE100", "#000000"]),
        club("RBL", "Leipzig", 1635, "RB Leipzig", "RB Leipzig", ["#DD0741", "#001F47"]),
        club("B04", "Leverkusen", 6, "Bayer 04 Leverkusen", "Bayer 04 Leverkusen", ["#E32221", "#000000"]),
        club("SGE", "Frankfurt", 91, "Eintracht Frankfurt", "Eintracht Frankfurt", ["#E1000F", "#000000"]),
        club("VFB", "Stuttgart", 16, "VfB Stuttgart", "VfB Stuttgart", ["#E32219", "#FFFFFF"]),
        club("SCF", "Freiburg", 112, "SC Freiburg", "SC Freiburg", ["#E2001A", "#000000"]),
        club("TSG", "Hoffenheim", 175, "TSG 1899 Hoffenheim", "TSG 1899 Hoffenheim", ["#1961B5", "#FFFFFF"]),
        club("M05", "Mainz", 81, "1. FSV Mainz 05", "1. FSV Mainz 05", ["#C3141E", "#FFFFFF"]),
        club("FCA", "Augsburg", 95, "FC Augsburg", "FC Augsburg", ["#BA3733", "#46714D"]),
        club("BMG", "Gladbach", 87, "Borussia Mönchengladbach", "Borussia Mönchengladbach", ["#000000", "#00A651"]),
        club("SVW", "Bremen", 134, "SV Werder Bremen", "SV Werder Bremen", ["#1D9053", "#FFFFFF"]),
        club("FCU", "Union Berlin", 80, "1. FC Union Berlin", "1. FC Union Berlin", ["#EB1923", "#FFED00"]),
        club("KOE", "Köln", 65, "1. FC Köln", "1. FC Köln", ["#ED1C24", "#FFFFFF"]),
        club("HSV", "Hamburg", 100, "Hamburger SV", "Hamburger SV", ["#0A3F86", "#FFFFFF"]),
        club("S04", "Schalke", 9, "FC Schalke 04", "FC Schalke 04", ["#004D9D", "#FFFFFF"]),
        club("ELV", "Elversberg", 198, "SV Elversberg", "SV 07 Elversberg", ["#000000", "#FFFFFF"]),
        club("SCP", "Paderborn", 31, "SC Paderborn 07", "SC Paderborn 07", ["#005CA9", "#000000"]),
    ],
    former: &[
        ("HDH", "1. FC Heidenheim 1846", Some("1. FC Heidenheim")),
        ("STP", "FC St. Pauli 1910", Some("FC St. Pauli")),
        ("WOB", "VfL Wolfsburg", Some("VfL Wolfsburg")),
        ("DSC", "Arminia Bielefeld", None),
        ("BSC", "Hertha BSC", None),
        ("KSV", "Holstein Kiel", None),
        ("SVD", "SV Darmstadt 98", None),
        ("SGF", "SpVgg Greuther Fürth 1903", None),
        ("BOC", "VfL Bochum 1848", None),
    ],
    live: Some("67162"),
    counted: &["FCU", "M05", "HSV", "SCF", "SCP", "TSG", "KOE", "BMG"],
    squads: &[("HSV", "Hamburger SV"), ("SCP", "SC Paderborn 07")],
};

/// Its matches come from `spain.rs`, so the club numbers are only our own.
pub const SPAIN: League = League {
    rules: &LA_LIGA,
    feed: None,
    past: "es.1",
    columns: &["La Liga", "LaLiga", "League"],
    below: ("Segunda División", &["Segunda División", "Segunda Division", "League"]),
    below_past: "es.2",
    clubs: &[
        club("ALA", "Alavés", 1, "Deportivo Alavés", "Deportivo Alavés", ["#0761AF", "#FFFFFF"]),
        club("ATH", "Athletic Bilbao", 2, "Athletic Bilbao", "Athletic Club", ["#EE2523", "#FFFFFF"]),
        club("ATM", "Atlético Madrid", 3, "Atlético Madrid", "Club Atlético de Madrid", ["#CB3524", "#FFFFFF"]),
        club("BAR", "Barcelona", 4, "FC Barcelona", "FC Barcelona", ["#A50044", "#004D98"]),
        club("BET", "Betis", 5, "Real Betis", "Real Betis Balompié", ["#0BB363", "#FFFFFF"]),
        club("CEL", "Celta Vigo", 6, "RC Celta de Vigo", "RC Celta de Vigo", ["#8AC3EE", "#FFFFFF"]),
        club("DEP", "Deportivo", 7, "Deportivo de A Coruña", "RC Deportivo La Coruña", ["#0072CE", "#FFFFFF"]),
        club("ELC", "Elche", 8, "Elche CF", "Elche CF", ["#05642C", "#FFFFFF"]),
        club("ESP", "Espanyol", 9, "RCD Espanyol", "RCD Espanyol de Barcelona", ["#007FC8", "#FFFFFF"]),
        club("GET", "Getafe", 10, "Getafe CF", "Getafe CF", ["#005999", "#FFFFFF"]),
        club("LEV", "Levante", 11, "Levante UD", "Levante UD", ["#B4053F", "#005CA5"]),
        club("MLG", "Málaga", 12, "Málaga CF", "Málaga CF", ["#0099D8", "#FFFFFF"]),
        club("OSA", "Osasuna", 13, "CA Osasuna", "CA Osasuna", ["#D91A21", "#0A346F"]),
        club("RAC", "Racing", 14, "Racing de Santander", "Real Racing Club de Santander", ["#00A650", "#FFFFFF"]),
        club("RAY", "Rayo Vallecano", 15, "Rayo Vallecano", "Rayo Vallecano de Madrid", ["#E53027", "#FFFFFF"]),
        club("RMA", "Real Madrid", 16, "Real Madrid CF", "Real Madrid CF", ["#FEBE10", "#00529F"]),
        club("RSO", "Real Sociedad", 17, "Real Sociedad", "Real Sociedad de Fútbol", ["#0067B1", "#FFFFFF"]),
        club("SEV", "Sevilla", 18, "Sevilla FC", "Sevilla FC", ["#D8061C", "#FFFFFF"]),
        club("VAL", "Valencia", 19, "Valencia CF", "Valencia CF", ["#EE3524", "#000000"]),
        club("VIL", "Villarreal", 20, "Villarreal CF", "Villarreal CF", ["#FFE667", "#005187"]),
    ],
    former: &[
        ("GIR", "Girona FC", Some("Girona FC")),
        ("MLL", "RCD Mallorca", Some("RCD Mallorca")),
        ("OVI", "Real Oviedo", Some("Real Oviedo")),
        ("ALM", "UD Almería", None),
        ("CAD", "Cádiz CF", None),
        ("GRA", "Granada CF", None),
        ("LEG", "CD Leganés", None),
        ("LPA", "UD Las Palmas", None),
        ("VLL", "Real Valladolid CF", None),
    ],
    live: None,
    counted: &[],
    squads: &[("LEV", "Levante UD")],
};

pub const ALL: [&League; 3] = [&ENGLAND, &GERMANY, &SPAIN];

impl League {
    /// Season articles: club, whether it is this season, title.
    pub fn articles(&self) -> Vec<(&'static str, bool, String)> {
        let now = self.clubs.iter().map(|c| (c.id, true, format!("2026–27 {} season", c.page)));
        let before = self.clubs.iter().map(|c| (c.id, c.page)).chain(self.former.iter().filter_map(|f| Some((f.0, f.2?))));
        now.chain(before.map(|(id, page)| (id, false, format!("2025–26 {page} season")))).collect()
    }

    pub fn past_id(&self, name: &str) -> Option<&'static str> {
        self.clubs.iter().find(|c| c.past == name).map(|c| c.id).or_else(|| self.former.iter().find(|f| f.1 == name).map(|f| f.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn ids_belong_to_one_club() {
        let mut seen: BTreeSet<&str> = crate::clubs::CLUBS.iter().map(|c| c.id).collect();
        for l in ALL {
            assert_eq!(l.clubs.len(), l.rules.clubs);
            for id in l.clubs.iter().map(|c| c.id).chain(l.former.iter().map(|f| f.0)) {
                assert!(seen.insert(id), "{id}");
            }
        }
    }
}
