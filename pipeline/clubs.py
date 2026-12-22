"""Club identities across the fixture feed and both Wikipedias."""
from dataclasses import dataclass


@dataclass(frozen=True)
class Club:
    id: str
    name: str
    page: str
    feed: str
    colors: tuple[str, str]

    def title(self, year: int) -> str:
        return f"{self.page} {year}-{year + 1}"

    def public(self) -> dict:
        return dict(id=self.id, name=self.name, shortName=self.name, colors=list(self.colors))


_ROWS = """
ATA|Atalanta|Atalanta Bergamasca Calcio|Atalanta BC|0057B8|101820
BOL|Bologna|Bologna Football Club 1909|Bologna FC 1909|A21C26|182B49
CAG|Cagliari|Cagliari Calcio|Cagliari Calcio|A41E35|142A46
COM|Como|Como 1907|Como 1907|0055A4|FFFFFF
FIO|Fiorentina|ACF Fiorentina|ACF Fiorentina|482C83|FFFFFF
FRO|Frosinone|Frosinone Calcio|Frosinone Calcio|FFDD00|005CA9
GEN|Genoa|Genoa Cricket and Football Club|Genoa CFC|A71930|002D62
INT|Inter|Football Club Internazionale Milano|FC Internazionale Milano|0068A8|000000
JUV|Juventus|Juventus Football Club|Juventus FC|000000|FFFFFF
LAZ|Lazio|Società Sportiva Lazio|SS Lazio|87D8F7|FFFFFF
LEC|Lecce|Unione Sportiva Lecce|US Lecce|FFD100|C8102E
MIL|Milan|Associazione Calcio Milan|AC Milan|FB090B|000000
MON|Monza|Associazione Calcio Monza|AC Monza|E31B23|FFFFFF
NAP|Napoli|Società Sportiva Calcio Napoli|SSC Napoli|008FD7|FFFFFF
PAR|Parma|Parma Calcio 1913|Parma Calcio 1913|FFDB00|003DA5
ROM|Roma|Associazione Sportiva Roma|AS Roma|8E1F2F|F0BC42
SAS|Sassuolo|Unione Sportiva Sassuolo Calcio|US Sassuolo Calcio|00A650|000000
TOR|Torino|Torino Football Club|Torino FC|81212B|FFFFFF
UDI|Udinese|Udinese Calcio|Udinese Calcio|000000|FFFFFF
VEN|Venezia|Venezia Football Club|Venezia FC|F58220|008754
"""
CLUBS: dict[str, Club] = {}
ALIASES: dict[str, str] = {}
for row in _ROWS.strip().splitlines():
    code, name, page, feed, primary, secondary = row.split("|")
    CLUBS[code] = Club(code, name, page, feed, ("#" + primary, "#" + secondary))
    ALIASES.update(dict.fromkeys((code, name, page, feed), code))

PRIOR_PAGES = {c.page: c.id for c in CLUBS.values()} | {
    "Unione Sportiva Cremonese": "CRE", "Hellas Verona Football Club": "VER",
    "Pisa Sporting Club": "PIS",
}
ALIASES.update(PRIOR_PAGES)
for row in """
EMP|Empoli FC
SAM|UC Sampdoria|Sampdoria
SPE|Spezia Calcio
SAL|US Salernitana 1919
VER|Hellas Verona FC
CRE|US Cremonese
PIS|AC Pisa 1909|Pisa SC
SAS|Sassuolo Calcio
REG|AC Reggiana 1919
CIT|AS Cittadella
BRE|Brescia Calcio
CAR|Carrarese Calcio
CES|Cesena FC
COS|Cosenza Calcio
SUD|FC Südtirol
JST|Juve Stabia
MAN|Mantova 1911 SSD
MOD|Modena FC
PAL|Palermo FC
BAR|SSC Bari
CTZ|US Catanzaro
PAD|Calcio Padova
PES|Delfino Pescara
AVE|US Avellino
ENT|Virtus Entella
""".strip().splitlines():
    code, *aliases = row.split("|")
    ALIASES.update(dict.fromkeys(aliases, code))


def club_id(alias: str) -> str:
    try:
        return ALIASES[alias.strip()]
    except KeyError:
        raise ValueError(f"Unknown club {alias!r}") from None
