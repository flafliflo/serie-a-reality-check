//! OpenLigaDB numbers can change between seasons. Domestic feeds use the names in the last column.
pub struct Club {
    pub numbers: &'static [u64],
    pub id: &'static str,
    pub league: &'static str,
    pub domestic: &'static str,
}

macro_rules! clubs {
    ($($id:literal, $country:literal, $name:literal, [$($num:literal),+];)*) => {
        pub const CLUBS: &[Club] = &[$(Club { numbers: &[$($num),+], id: $id, league: $country, domestic: $name }),*];
    };
}

clubs! {
"BRU","be","Club Brugge KV",[1210];
"AVL","en","Aston Villa FC",[438];
"AEK","gr","AEK Athen",[1217];
"LASK","at","LASK",[5139];
"RMA","es","Real Madrid CF",[1133];
"INT","it","FC Internazionale Milano",[733];
"FCP","pt","FC Porto",[375];
"MCI","en","Manchester City FC",[4244];
"BVB","de","Borussia Dortmund",[7];
"VIL","es","Villarreal CF",[382,4200];
"LIL","fr","Lille OSC",[1204,1823];
"BET","es","Real Betis Balompié",[1804];
"BAR","es","FC Barcelona",[356,1273];
"FEY","nl","Feyenoord Rotterdam",[1770];
"VFB","de","VfB Stuttgart",[16];
"VIK","no","Viking",[1484];
"LIV","en","Liverpool FC",[370,1223];
"ATM","es","Club Atlético de Madrid",[4241,2549];
"PSG","fr","Paris Saint-Germain FC",[2281,4363];
"SLO","sk","ŠK Slovan Bratislava",[5699];
"NAP","it","SSC Napoli",[2331,1160];
"ARS","en","Arsenal FC",[2617];
"SPO","pt","Sporting Clube de Portugal",[1205,4604];
"GAL","tr","Galatasaray",[2554];
"PSV","nl","PSV",[376];
"SHA","ua","FK Shakhtar Donetsk",[1186];
"FEN","tr","Fenerbahçe",[366];
"ROM","it","AS Roma",[378];
"FCB","de","FC Bayern München",[40];
"BOD","no","Bodø/Glimt",[5707];
"MUN","en","Manchester United FC",[2556];
"SAB","az","Sabah",[8798];
"COM","it","Como 1907",[8787];
"RBL","de","RB Leipzig",[1635];
"SLP","cz","Slavia Praha",[4578];
"RCL","fr","Racing Club de Lens",[5962];
"NEW","en","Newcastle United FC",[1075];
"ATH","es","Athletic Club",[1135];
"AJX","nl","AFC Ajax",[455];
"BEN","pt","Sport Lisboa e Benfica",[1179,1816];
"ATA","it","Atalanta BC",[1807];
"ASM","fr","AS Monaco FC",[2547];
"OM","fr","Olympique de Marseille",[2557];
"TOT","en","Tottenham Hotspur",[2559];
"CHE","en","Chelsea FC",[364];
"JUV","it","Juventus FC",[369];
"OLY","gr","Olympiakos Piraeus",[436];
"QAR","az","Qarabag FK",[4458];
"CPH","dk","FC Copenhagen",[453];
"USG","be","Union Saint-Gilloise",[4825];
"B04","de","Bayer 04 Leverkusen",[6];
"PAP","cy","Paphos FC",[7081];
"KAI","kz","Kairat",[7082];
"SGE","de","Eintracht Frankfurt",[91];
"BOL","it","Bologna FC 1909",[1161];
"DZG","hr","GNK Dinamo Zagreb",[1208];
"YBO","ch","BSC Young Boys",[1221];
"BREST","fr","Stade Brestois 29",[2484];
"STG","at","Sturm Graz",[2491];
"RBS","at","RB Salzburg",[252];
"CEL","sc","Celtic FC",[2804];
"SPA","cz","AC Sparta Praha",[4199];
"GIR","es","Girona FC",[4573];
"CRV","rs","FK Crvena Zvezda",[4606];
"MIL","it","AC Milan",[521];
}

/// Other names of the openfootball files, by league. Without them a club starts again as a stranger.
const OTHER_NAMES: &[(&str, &str, &str)] = &[
    ("at", "FC Red Bull Salzburg", "RBS"),
    ("at", "SK Sturm Graz", "STG"),
    ("fr", "AS Monaco", "ASM"),
    ("fr", "ES Troyes AC", "fr/ESTAC Troyes"),
    ("fr", "Olympique Marseille", "OM"),
    ("fr", "Paris Saint-Germain", "PSG"),
    ("fr", "RC Lens", "RCL"),
    ("fr", "RC Strasbourg Alsace", "fr/RC Strasbourg"),
    ("fr", "Stade Rennais FC 1901", "fr/Stade Rennais"),
    ("nl", "AZ", "nl/AZ Alkmaar"),
    ("nl", "FC Twente '65", "nl/FC Twente"),
    ("nl", "Feyenoord", "FEY"),
    ("nl", "NEC", "nl/NEC Nijmegen"),
    ("nl", "PSV Eindhoven", "PSV"),
    ("nl", "SBV Vitesse", "nl/Vitesse"),
    ("nl", "SC Cambuur-Leeuwarden", "nl/SC Cambuur"),
    ("nl", "SC Heerenveen", "nl/sc Heerenveen"),
    ("pt", "Boavista FC", "pt/Boavista"),
    ("pt", "GD Estoril Praia", "pt/GD Estoril"),
    ("pt", "Gil Vicente FC", "pt/Gil Vicente"),
    ("pt", "SL Benfica", "BEN"),
    ("pt", "Sporting CP", "SPO"),
    ("pt", "Sporting Clube de Braga", "pt/Sporting Braga"),
];

/// The one key of a club: its short id, or league and name for clubs outside our lists.
pub fn key(league: &str, name: &str) -> String {
    let name = name.trim();
    let known = CLUBS.iter().find(|c| c.league == league && (c.domestic == name || c.id == name)).map(|c| c.id);
    let other = || OTHER_NAMES.iter().find(|o| o.0 == league && o.1 == name).map(|o| o.2);
    known.or_else(other).map_or_else(|| format!("{league}/{name}"), String::from)
}

/// The league of a key.
pub fn league(key: &str) -> Option<&str> {
    CLUBS.iter().find(|c| c.id == key).map(|c| c.league).or_else(|| key.split_once('/').map(|k| k.0))
}
