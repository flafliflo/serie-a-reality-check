"""Transfers and careers from Italian Wikipedia: python -m pipeline.extras [--offline].

Runs after build_data. These are additions to the site, so any failure keeps the last good file.
"""
import argparse
import json
from pathlib import Path
import re
import sys

from .build_data import ROOT, encode, publication_lock
from .clubs import CLUBS
from .fetch import IT, italian, request
from .players import key, plain
from .wikitext import NOISE, blocks, links, split, templates

ROLES = {"P": "GK", "D": "DF", "C": "MF", "A": "FW"}
MONEY = re.compile(r"(\d+(?:[.,]\d+)?)\s*(?:milion[ei]|mln|mio|M)\b\.?\s*(?:di\s+)?(?:€|euro)", re.I)


def text_of(page: dict) -> str:
    return (page.get("revisions") or [{}])[0].get("slots", {}).get("main", {}).get("content") or ""


def clean(raw: str) -> str:
    """Readable text of a club or player cell."""
    raw = NOISE.sub("", raw)
    for body in list(blocks(raw, "{{")):
        name, *args = split(body)
        found = re.fullmatch(r"(?:Calcio|Naz|NazU)\s+(.+)", name.strip(), re.I)
        raw = raw.replace("{{" + body + "}}", found[1] if found else "")
    for body in list(blocks(raw, "[[")):
        raw = raw.replace("[[" + body + "]]", "" if body.lower().startswith(("file:", "immagine:")) else split(body)[-1])
    return re.sub(r"\s+", " ", re.sub(r"<[^>]+>|'{2,}|→|&nbsp;", " ", raw)).strip(" -–")


def kind_of(mode: str) -> str:
    m = mode.casefold()
    if "fine prestito" in m or "rientro" in m:
        return "loanEnd"
    if "svincolat" in m or "scadenza" in m or "fine contratto" in m or "parametro zero" in m:
        return "free"
    if "risoluzione" in m or "rescissione" in m or "ritir" in m:
        return "released"
    if ("riscatt" in m or "opzione" in m) and "esercitat" in m or m.startswith("riscatt"):
        return "bought"
    if "prestito" in m:
        return "loanObligation" if "obbligo" in m else "loanOption" if "diritto" in m or "opzione" in m else "loan"
    if "obbligo" in m:
        return "bought"
    return "permanent" if "definitiv" in m or "acquist" in m or "cession" in m else "other"


def transfers(text: str, team: str) -> list[dict]:
    text = NOISE.sub("", text)
    start = re.search(r"(?m)^==\s*Calciomercato\s*==", text)
    if not start:
        return []
    rest = text[start.end():]
    end = re.search(r"(?m)^==[^=]", rest)
    rows, window = [], "summer"
    direction = None
    # A header row sets the direction, a heading sets the window, any other row is one move.
    for chunk in re.split(r"\n\|-[^\n]*", rest[:end.start() if end else None]):
        body = "\n".join(l for l in chunk.splitlines() if not l.startswith(("!", "=", "{|", "|}", "{{colonne", "{{Colonne")))
        cells = [c.strip("| \n") for c in split(("\n" + body).replace("\n|", "||"), "||")]
        while cells and cells[0] not in ROLES:
            cells.pop(0)
        if len(cells) >= 4 and direction and clean(cells[1]):
            role, name, club, mode = cells[:4]
            target, display = next(links(name), (clean(name), clean(name)))
            mode = clean(mode)
            kind = kind_of(mode)
            money = MONEY.search(mode)
            fee = float(money[1].replace(",", ".")) if money else 0.0 if "gratuit" in mode.casefold() else None
            rows.append(dict(team=team, direction=direction, window=window, position=ROLES[role], target=target,
                             name=plain(target if "[[" in name else display), club=clean(club) or None, kind=kind, fee=fee))
        # Headings after the last row of a table belong to the next one.
        for line in chunk.splitlines():
            if line.startswith("==="):
                low = line.casefold()
                window = "winter" if "invernale" in low else "summer" if "estiva" in low else "outside"
            elif line.startswith("!"):
                low = line.casefold()
                direction = "in" if "acquist" in low else "out" if "cession" in low else direction
    return rows


def total(raw: str) -> int | None:
    numbers = [int(n) for n in re.findall(r"\d+", raw)]
    return sum(numbers) if numbers else None


def career(text: str) -> dict | None:
    """Birth date and senior clubs from the infobox."""
    text = NOISE.sub("", text)
    box = next(templates(text, "Sportivo"), None)
    if box is None:
        return None
    bio = next(templates(text, "Bio"), None)
    born = None
    if bio:
        from .parse import MONTHS
        day = re.fullmatch(r"(\d+)[º°]?\s+([a-z]+)", bio.fields.get("giornomesenascita", "").lower())
        year = bio.fields.get("annonascita", "")
        if day and day[2] in MONTHS and re.fullmatch(r"\d{4}", year):
            born = f"{year}-{MONTHS.index(day[2]) + 1:02}-{int(day[1]):02}"
    clubs = []
    for table in templates(box.fields.get("squadre", ""), "Carriera sportivo"):
        if len(table.args) % 3:
            return None
        for years, club, stats in zip(*[iter(table.args)] * 3):
            now = bool(re.search(r"\d\s*[-–]\s*$", NOISE.sub("", years).strip()))
            years = clean(years).replace("–", "-")
            if not re.match(r"\d{4}", years) or not clean(club):
                continue
            apps, _, goals = stats.partition("(")
            n = total(goals)
            clubs.append(dict(years=years, now=now, club=clean(club), loan="→" in club, apps=total(apps),
                              goals=None if "-" in goals or "−" in goals else n, conceded=n if "-" in goals or "−" in goals else None))
    return dict(born=born, clubs=clubs) if clubs else None


def biographies(titles: list[str]) -> dict[str, dict]:
    """Page per requested title. Missing pages are normal for young players."""
    found = {}
    for i in range(0, len(titles), 50):
        part = titles[i:i + 50]
        params = dict(action="query", prop="revisions", rvprop="content", rvslots="main", rvsection=0, redirects=1, titles="|".join(part))
        pages, moved = {}, {}
        for _ in range(12):
            payload = request(IT, params)
            for step in ("normalized", "redirects"):
                moved.update({m["from"]: m["to"] for m in payload["query"].get(step, [])})
            pages.update({p["title"]: text_of(p) for p in payload["query"].get("pages", []) if text_of(p)})
            if "continue" not in payload:
                break
            params = params | payload["continue"]
        for title in part:
            end = title
            for _ in range(3):
                end = moved.get(end, end)
            if end in pages:
                found[title] = pages[end]
    return found


def title_of(player: dict) -> str:
    return player.get("squadTarget") or player["id"].split(":", 1)[1].replace("_", " ")


def build(cache: Path, out: Path, offline: bool) -> dict:
    players = json.loads((out / "players.json").read_bytes())["players"]
    if offline:
        pages = json.loads((cache / "it_clubs_2026-27.json").read_bytes())["query"]["pages"]
    else:
        pages = italian([c.title(2026) for c in CLUBS.values()])["query"]["pages"]
    by_title = {c.title(2026): c.id for c in CLUBS.values()}
    moves = [m for p in sorted(pages, key=lambda p: p["title"]) for m in transfers(text_of(p), by_title[p["title"]])]
    counts = {t: sum(m["team"] == t for m in moves) for t in CLUBS}
    if sum(n < 5 for n in counts.values()) > 3:
        raise ValueError(f"Too few transfers: {counts}")
    ids = {}
    for p in players:
        for name in (title_of(p), p["name"]):
            ids.setdefault((p["teamId"], key(name)), p["id"])
    anywhere = {}
    for p in players:
        if p["apps"] and not p["leftClub"]:
            anywhere.setdefault(key(title_of(p)), p["id"])
    for m in moves:
        target = m.pop("target")
        here = ids.get((m["team"], key(target))) or ids.get((m["team"], key(m["name"])))
        m["player"] = here if m["direction"] == "in" else anywhere.get(key(target))
    old = json.loads((out / "extras.json").read_bytes()) if (out / "extras.json").exists() else {}
    if offline:
        careers = old.get("careers", {})
    else:
        texts = biographies(sorted({title_of(p) for p in players}))
        careers = {p["id"]: c for p in players if title_of(p) in texts and (c := career(texts[title_of(p)]))}
        if len(careers) < 0.8 * len(old.get("careers", {})):
            raise ValueError(f"Only {len(careers)} careers read")
    return dict(transfers=moves, careers=dict(sorted(careers.items())))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    out = ROOT / "data"
    try:
        with publication_lock(out):
            doc = encode(build(ROOT / ".cache/raw", out, args.offline))
            changed = not (out / "extras.json").exists() or (out / "extras.json").read_bytes() != doc
            if changed:
                (out / "extras.json").write_bytes(doc)
    except (ValueError, OSError, RuntimeError, KeyError, IndexError) as exc:
        if not (out / "extras.json").exists():
            sys.exit(f"Extras failed: {exc}")
        print(f"::warning::Kept previous transfers and careers: {exc}")
    else:
        print("Updated extras." if changed else "Extras unchanged.")
