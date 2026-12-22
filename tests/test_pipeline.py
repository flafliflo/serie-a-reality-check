from datetime import date
from io import BytesIO
from itertools import permutations
import json
from urllib.error import HTTPError

import pytest

from pipeline import build_data, extras
from pipeline.clubs import CLUBS, PRIOR_PAGES, club_id
from pipeline.fetch import AGENT, italian, request
from pipeline.parse import combine, fixtures, grid, match_boxes, score
from pipeline.players import player_rows

TABLE = """{{Statistiche dei giocatori
|Competizione1=Coppa Italia|Competizione2=Serie A
| ''{{Sortname|N.|González|Nicolás González (calciatore 1998)|nolink=1}}''
{{Sommastat|8|2|1|0|4|1|-|0}}
| {{Sortname|L.|Ferri|nolink=1}}
{{Sommastat|0|-|-|-|1|-0|-|-}}}}"""

SQUAD = """{{Calciatore in rosa|n=4|nome=[[Nicolás González (calciatore 1998)|Nico González]]
|ruolo=A|nazione=ARG}}"""


def test_nested_player_rows():
    comp, (fw, gk) = player_rows(SQUAD + TABLE, "ATA")
    assert comp == "Serie A"
    assert fw["target"] == "Nicolás González (calciatore 1998)"
    assert (fw["name"], fw["apps"], fw["goals"], fw["yellow"]) == ("Nicolás González", 4, 1, 0)
    assert fw["leftClub"] and fw["position"] == "FW" and fw["number"] == 4
    assert (gk["name"], gk["conceded"], gk["position"]) == ("L. Ferri", 0, "GK")
    assert gk["goals"] == 0 and not gk["leftClub"]


def test_accent_and_display_join_without_guessing():
    squad = "{{Calciatore in rosa|nome=[[Footballer (1998)|Nicolás González]]|ruolo=C|n=14}}"
    stats = TABLE.replace("Nicolás González (calciatore 1998)", "Nicolas Gonzalez")
    _, rows = player_rows(squad + stats, "ATA")
    assert rows[0]["position"] == "MF"
    _, rows = player_rows(stats, "ATA")
    assert rows[0]["position"] is None


def test_grid():
    text = "{{#invoke:Sports table|main|match_ATA_BOL=[[Derby|1–0]]|match_BOL_ATA= |match_INT_MIL=[[Derby|a]]}}"
    assert grid(text) == {"ATA-BOL": (1, 0), "BOL-ATA": None, "INT-MIL": None}


@pytest.mark.parametrize(("raw", "expected"), [
    ({"ft": [1, 0], "ht": [0, 0]}, (1, 0)), ([0, 0], (0, 0)), (None, None)])
def test_feed_shapes(raw, expected):
    row = dict(team1="AC Milan", team2="AS Roma", round="Matchday 2", date="2026-09-01")
    if raw is not None:
        row["score"] = raw
    assert fixtures({"matches": [row]})[0]["score"] == expected


@pytest.mark.parametrize("raw", [[1, -1], [False, 0], [1], "1-0"])
def test_impossible_scores(raw):
    with pytest.raises(ValueError, match="Impossible score"):
        score(raw)


def test_unknown_club():
    with pytest.raises(ValueError, match="Unknown club"):
        club_id("Made-up FC")


def test_sections_and_conflict():
    box = """{{Incontro di club|Squadra 1=Atalanta|Squadra 2=Bologna|Giornomese=23 agosto
    |Anno=2026|Turno=1ª giornata|Punteggio 1=2|Punteggio 2=0
    |Marcatori 1={{Gol|22||41|rig}} [[Mario Rossi|Rossi]]}}"""
    boxes = match_boxes("=== Serie A ===\n" + box + "\n=== Coppa Italia ===\n" + box, "ATA")
    assert len(boxes) == 1 and boxes[0]["date"] == "2026-08-23"
    assert [s["minute"] for s in boxes[0]["scorers"]["home"]] == ["22", "41"]
    fixture = dict(id="ATA-BOL", home="ATA", away="BOL", date="2026-08-22", round="Matchday 1", score=(0, 2))
    warnings = []
    match = combine(fixture, (1, 0), boxes, warnings)
    assert (match["homeGoals"], match["awayGoals"], match["scorers"]) == (1, 0, None)
    assert match["date"] == "2026-08-23" and match["originalDate"] == "2026-08-22"
    assert any("scores" in w for w in warnings)


class Response(BytesIO):
    def __init__(self, data, headers=None):
        super().__init__(json.dumps(data).encode())
        self.headers = headers or {}


def test_retry_after_and_maxlag():
    calls, sleeps = [], []
    def transport(req, timeout):
        calls.append(req)
        assert timeout > 0 and req.get_method() == "POST"
        assert req.get_header("User-agent") == AGENT and b"maxlag=5" in req.data
        if len(calls) == 1:
            raise HTTPError(req.full_url, 429, "busy", {"Retry-After": "7"}, BytesIO())
        if len(calls) == 2:
            return Response({"error": {"code": "maxlag"}}, {"Retry-After": "9"})
        return Response({"ok": True})
    assert request("https://example.invalid", {"action": "query"}, transport, sleeps.append) == {"ok": True}
    assert sleeps == [7, 9]


def test_retry_limit_and_fatal_api_error():
    sleeps = []
    def busy(*args, **kwargs):
        return Response({"error": {"code": "maxlag"}})
    with pytest.raises(RuntimeError, match="three attempts"):
        request("https://example.invalid", transport=busy, sleep=sleeps.append)
    assert sleeps == [1, 2]
    with pytest.raises(ValueError, match="badvalue"):
        request("https://example.invalid", transport=lambda *a, **k: Response({"error": {"code": "badvalue"}}))


def test_batch_continuation_and_truncation():
    def page(title):
        return dict(title=title, revisions=[dict(slots={"main": {"content": "sample"}})])
    replies = iter([{"query": {"pages": [page("A")]}, "continue": {"continue": "x"}},
                    {"query": {"pages": [dict(title="B")]}}, {"query": {"pages": [page("B")]}}])
    calls = []
    def get(url, params):
        calls.append(params.copy())
        return next(replies)
    assert len(italian(["A", "B"], get)["query"]["pages"]) == 2
    assert calls[1]["continue"] == "x" and calls[2]["titles"] == "B"


@pytest.fixture
def inputs():
    def page(title, text):
        return dict(title=title, revisions=[dict(timestamp="2026-12-20T00:00:00Z", slots={"main": {"content": text}})])
    current = [page(c.title(2026), TABLE.replace("Nicolás González", c.name)) for c in CLUBS.values()]
    prior = [page(name + " 2025-2026", TABLE.replace("Serie A", "Serie B")) for name in PRIOR_PAGES]
    pairs = list(permutations(CLUBS, 2))
    cells = "|".join(f"match_{h}_{a}=" + ("2–0" if i == 0 else "") for i, (h, a) in enumerate(pairs))
    league = dict(title="League", revid=1, wikitext="{{#invoke:Sports table|main|" + cells + "}}")
    rows = [dict(team1=h, team2=a, round=f"Matchday {1+i//10}", date=date(2026, 8, 23).isoformat())
            for i, (h, a) in enumerate(pairs)]
    return current + prior, league, {("2026-27", 1): {"matches": rows}}


def test_publication(monkeypatch, tmp_path, inputs):
    out = tmp_path / "data"
    monkeypatch.setattr(build_data, "load", lambda *args: inputs)
    assert build_data.build(tmp_path, out, True)
    def snapshot():
        return {p.name: (p.read_bytes(), p.stat().st_mtime_ns) for p in out.iterdir()}
    before = snapshot()
    assert not build_data.build(tmp_path, out, True)
    assert before == snapshot()
    inputs[1]["wikitext"] = inputs[1]["wikitext"].replace("2–0", "")
    with pytest.raises(ValueError, match="vanished"):
        build_data.build(tmp_path, out, True)
    assert before == snapshot()
    inputs[0].pop()
    with pytest.raises(ValueError, match="club page"):
        build_data.build(tmp_path, out, True)
    assert before == snapshot()
    def failed(*args):
        raise OSError("unavailable")
    monkeypatch.setattr(build_data, "load", failed)
    with pytest.raises(OSError):
        build_data.build(tmp_path, out, False)
    assert before == snapshot()


def test_prior_season_transfer(inputs):
    pages, league, feeds = inputs
    old = next(p for p in pages if p["title"] == "Atalanta Bergamasca Calcio 2025-2026")
    new = next(p for p in pages if p["title"] == "Bologna Football Club 1909 2026-2027")
    old["revisions"][0]["slots"]["main"]["content"] = TABLE.replace("Serie A", "Serie B").replace("Nicolás González", "Transfer Player")
    new["revisions"][0]["slots"]["main"]["content"] = TABLE.replace("Nicolás González", "Transfer Player")
    docs = build_data.documents((pages, league, feeds), {})
    player, = [p for p in docs["players"]["players"] if p["name"] == "Transfer Player"]
    assert player["teamId"] == "BOL" and player["lastSeason"] == dict(apps=4, goals=1, competition="Serie B")


def test_replacement_failure_rolls_back(monkeypatch, tmp_path, inputs):
    from pathlib import Path

    out = tmp_path / "data"
    monkeypatch.setattr(build_data, "load", lambda *args: inputs)
    build_data.build(tmp_path, out, True)
    before = {p.name: p.read_bytes() for p in out.iterdir()}
    inputs[0][0]["revisions"][0]["slots"]["main"]["content"] += SQUAD
    replace = Path.replace
    def fail_final(self, dest):
        if dest.name == "season.json":
            raise OSError("locked destination")
        return replace(self, dest)
    monkeypatch.setattr(Path, "replace", fail_final)
    with pytest.raises(OSError, match="locked destination"):
        build_data.build(tmp_path, out, True)
    assert {p.name: p.read_bytes() for p in out.iterdir()} == before


@pytest.mark.parametrize(("english","italian","feed","winner"), [
    ((0,10), [(4,0),(4,0)], None, (4,0)),
    ((0,10), [(4,0),(4,0)], (0,10), (4,0)),
    ((2,1), [(0,0),(2,1)], (0,0), (2,1)),
    ((1,1), [(0,0),(2,1)], (3,0), (1,1)),
    (None, [(0,0),(2,1)], (2,1), (2,1)),
])
def test_votes(english, italian, feed, winner):
    f = dict(id="ATA-BOL", home="ATA", away="BOL", round="Matchday 1", date="2026-08-22", score=feed)
    boxes = [dict(team=t, score=s, date=None, matchday=1, scorers={"home":[],"away":[]})
             for t,s in zip(("ATA","BOL"),italian)]
    warnings = []
    m = combine(f,english,boxes,warnings)
    assert (m["homeGoals"],m["awayGoals"]) == winner
    assert any("scores" in w for w in warnings)


def test_independent_page_recovery(inputs):
    good = build_data.documents(inputs,{})
    def damage(title):
        page, = [p for p in inputs[0] if p["title"]==title]
        page["revisions"][0]["slots"]["main"]["content"] = "{{broken"
    damage(CLUBS["ATA"].title(2026))
    damage(CLUBS["BOL"].title(2025))
    with pytest.raises(ValueError,match="no prior player data"):
        build_data.documents(inputs,{})
    recovered = build_data.documents(inputs,good["season"],good["players"])
    assert recovered["players"] == good["players"]
    assert sum("retained previous" in w for w in recovered["validation"]["warnings"]) == 2
    damage(CLUBS["COM"].title(2026))
    damage(CLUBS["INT"].title(2026))
    with pytest.raises(ValueError,match="three clubs"):
        build_data.documents(inputs,good["season"],good["players"])


def test_malformed_cell_and_box():
    warnings = []
    text = "{{#invoke:Sports table|main|match_ATA_BOL=oops|match_BOL_ATA=1–0}}"
    assert grid(text,warnings)=={"ATA-BOL":None,"BOL-ATA":(1,0)}
    boxes = match_boxes("=== Serie A ===\n{{Incontro di club|Sport=calcio}}"
                        "{{Incontro di club|Squadra 1=Atalanta|Squadra 2=Bologna}}","ATA",warnings)
    assert len(boxes)==1 and len(warnings)==2


def test_transfer_rows():
    text = """== Calciomercato ==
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
| A || [[No]] || x || ''definitivo''"""
    rows = extras.transfers(text, "ROM")
    assert [(r["target"], r["name"], r["club"], r["kind"], r["fee"], r["direction"], r["window"]) for r in rows] == [
        ("Mario Rossi (calciatore 2000)", "Mario Rossi", "Porto", "permanent", 25.5, "in", "summer"),
        ("Luca Bianchi", "Luca Bianchi", None, "free", None, "in", "summer"),
        ("Ugo Verdi", "Ugo Verdi", "Lecce", "loanOption", 3.0, "in", "summer"),
        ("Aldo Neri", "Aldo Neri", "Pisa", "loanEnd", None, "out", "summer"),
        ("Ivo Blu", "Ivo Blu", "Bari", "bought", None, "in", "winter")]


def test_career_infobox():
    text = """{{Sportivo|Nome=X|Squadre={{Carriera sportivo|sport=calcio
|2014-2015|→ Elche<ref>In prestito</ref>|31+2 (3+1)
|2018-|{{Calcio Atalanta|N}}|277 (-50)}}
|SquadreNazionali={{Carriera sportivo|2014-|Croazia|94 (12)}}}}{{Bio|GiornoMeseNascita=9 febbraio|AnnoNascita=1995}}"""
    result = extras.career(text)
    assert result["born"] == "1995-02-09"
    assert [(c["club"], c["loan"], c["now"], c["apps"], c["goals"], c["conceded"]) for c in result["clubs"]] == [
        ("Elche", True, False, 33, 4, None), ("Atalanta", False, True, 277, None, 50)]
    assert extras.career("nothing") is None
