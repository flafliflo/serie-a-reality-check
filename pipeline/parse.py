"""Fixture, result-grid and league match-box readers."""
from datetime import date
import re
from itertools import chain
from collections import Counter

from .clubs import CLUBS, club_id
from .wikitext import NOISE, links, templates

MONTHS = "gennaio febbraio marzo aprile maggio giugno luglio agosto settembre ottobre novembre dicembre".split()


def score(value: list | dict | None) -> tuple[int, int] | None:
    if isinstance(value, dict):
        value = value.get("ft")
    if value is None:
        return None
    if not isinstance(value, list) or len(value) != 2 or any(type(n) is not int or n < 0 for n in value):
        raise ValueError(f"Impossible score {value!r}")
    return tuple(value)


def grid(text: str, warnings: list[str] | None = None) -> dict[str, tuple[int, int] | None]:
    results = {}
    for table in templates(NOISE.sub("", text), "#invoke:Sports table"):
        for field, raw in table.fields.items():
            if not field.startswith("match_"):
                continue
            try:
                _, home, away = field.upper().split("_")
                mid = f"{club_id(home)}-{club_id(away)}"
            except ValueError as exc:
                if warnings is None:
                    raise
                warnings.append(f"Ignored malformed English grid key {field}: {exc}")
                continue
            value = next(links(raw), ("", raw))[1]
            if not value or re.fullmatch("[A-Za-z]", value):
                results[mid] = None
            else:
                match = re.fullmatch(r"(\d+)\s*[-–]\s*(\d+)", value)
                if not match:
                    if warnings is None:
                        raise ValueError(f"{mid}: invalid grid cell {raw!r}")
                    warnings.append(f"{mid}: ignored invalid grid cell {raw!r}")
                    results[mid] = None
                    continue
                results[mid] = tuple(map(int, match.groups()))
    return results


def league_text(text: str) -> str:
    active = False
    chunks = []
    start = 0
    for heading in re.finditer(r"(?m)^(={2,})\s*([^=\n]+?)\s*\1[ \t]*$", text):
        if active:
            chunks.append(text[start:heading.start()])
        if len(heading[1]) <= 3:
            active = heading[2].strip().casefold() in {"serie a", "girone di andata", "girone di ritorno"}
        start = heading.end()
    if active:
        chunks.append(text[start:])
    return "\n".join(chunks)


def scorers(raw: str) -> list[dict]:
    events = []
    for line in re.split(r"<br\s*/?>", raw, flags=re.I):
        people = list(links(line))
        if len(people) != 1:
            continue
        for goal in chain(templates(line, "goal"), templates(line, "gol")):
            for index in range(0, len(goal.args), 2):
                minute = goal.args[index].strip("'′ ")
                if re.fullmatch(r"\d+(?:\s*\+\s*\d+)?", minute):
                    kind = (goal.args[index + 1:index + 2] or [""])[0].lower().strip(".")
                    events.append(dict(player=people[0][0], minute=minute.replace(" ", ""),
                                       kind={"rig": "penalty", "aut": "ownGoal", "a": "ownGoal"}.get(kind, "goal")))
    return sorted(events, key=lambda e: (e["player"], e["minute"], e["kind"]))


def match_boxes(text: str, team: str, warnings: list[str] | None = None) -> list[dict]:
    boxes = []
    for box in templates(league_text(NOISE.sub("", text)), "Incontro di club"):
        try:
            boxes.append(parse_box(box.fields, team))
        except (KeyError, ValueError, IndexError) as exc:
            if warnings is None:
                raise
            warnings.append(f"{team}: ignored malformed match box ({exc})")
    return boxes


def parse_box(f: dict, team: str) -> dict:
    home, away = (club_id(f["squadra " + side]) for side in "12")
    if team not in (home, away) or home not in CLUBS or away not in CLUBS:
        raise ValueError(f"{team}: unexpected league box {home}-{away}")
    values = [f.get("punteggio " + side, "") for side in "12"]
    result = None if values == ["", ""] else score([int(v) for v in values])
    dm = re.fullmatch(r"(\d+)[º°]?\s+([a-z]+)", f.get("giornomese", "").lower())
    day = None
    if dm and f.get("anno", "").isdecimal():
        day = date(int(f["anno"]), MONTHS.index(dm[2]) + 1, int(dm[1])).isoformat()
    round_num = re.search(r"\d+", f.get("turno", ""))
    return dict(id=f"{home}-{away}", team=team, date=day, score=result,
                      matchday=int(round_num[0]) if round_num else None,
                      scorers={k: scorers(f.get("marcatori " + side, ""))
                               for k, side in (("home", "1"), ("away", "2"))})


def fixtures(raw: dict) -> list[dict]:
    rows = []
    for m in raw["matches"]:
        home, away = club_id(m["team1"]), club_id(m["team2"])
        rows.append(dict(id=f"{home}-{away}", home=home, away=away, round=m["round"],
                         date=date.fromisoformat(m["date"]).isoformat(), score=score(m.get("score"))))
    return rows


def combine(fixture: dict, primary: tuple | None, boxes: list[dict], warnings: list[str]) -> dict:
    mid = fixture["id"]
    day = int(re.fullmatch(r"Matchday (\d+)", fixture["round"])[1])
    sources = {"English grid": primary, "openfootball": fixture["score"]}
    boxes = sorted(boxes, key=lambda b: b["team"] != fixture["home"])
    for b in boxes:
        sources["Italian " + b["team"]] = b["score"]
    votes = Counter(s for s in sources.values() if s is not None)
    home = sources.get("Italian " + fixture["home"])
    away = sources.get("Italian " + fixture["away"])
    preference = [home if home == away else None, primary, home, away, fixture["score"]]
    result = max((s for s in preference if s is not None), key=votes.get, default=None)
    if len({s for s in sources.values() if s is not None}) > 1 or (result and primary is None):
        warnings.append(f"{mid}: scores {sources}")
    if {b["team"] for b in boxes} != {fixture["home"], fixture["away"]} or len(boxes) != 2:
        warnings.append(f"{mid}: Italian box pages {[b['team'] for b in boxes]}")
    dated = [b["date"] for b in boxes if b["date"]]
    chosen_date = dated[0] if dated else fixture["date"]
    if any(d != fixture["date"] for d in dated):
        warnings.append(f"{mid}: dates openfootball {fixture['date']}, Italian {dated}")
    if any(b["matchday"] not in (None, day) for b in boxes):
        warnings.append(f"{mid}: Italian round differs from matchday {day}")
    selected = None
    if result:
        options = []
        for b in boxes:
            if b["score"] != result:
                if b["score"] is None:
                    warnings.append(f"{mid}: missing Italian score on {b['team']}")
                continue
            detail = b["scorers"]
            if (len(detail["home"]), len(detail["away"])) == result:
                options.append(detail)
            else:
                warnings.append(f"{mid}: incomplete scorers on {b['team']}")
        if options:
            selected = options[0]
            if any(other != selected for other in options):
                warnings.append(f"{mid}: Italian scorer lists disagree")
    return dict(id=mid, matchday=day, date=chosen_date, originalDate=fixture["date"],
                home=fixture["home"], away=fixture["away"], homeGoals=result[0] if result else None,
                awayGoals=result[1] if result else None, scorers=selected)
