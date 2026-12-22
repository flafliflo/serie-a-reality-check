"""Build the four public JSON files with python -m pipeline.build_data [--offline]."""
import argparse
from collections import defaultdict
from contextlib import contextmanager
from datetime import datetime, timezone
import json
import os
from pathlib import Path
from tempfile import NamedTemporaryFile
from urllib.parse import quote

from .clubs import CLUBS, PRIOR_PAGES
from .fetch import FEEDS, load
from .parse import combine, fixtures, grid, match_boxes
from .players import player_rows
from .validate import validate

ROOT = Path(__file__).resolve().parents[1]
SEASON = "2026-27"


def source(name: str, url: str, licence: str, timestamp: str | None = None) -> dict:
    return dict(name=name, url=url, licence=licence, revisionTimestamp=timestamp)


def documents(inputs: tuple, previous: dict, old_players: dict | None = None) -> dict[str, dict]:
    pages, league, feeds = inputs
    warnings, sources, players = [], [], []
    teams = []
    boxes, prior = defaultdict(list), defaultdict(list)
    old_players = old_players or {}
    old_rows = defaultdict(list)
    for record in old_players.get("players", []):
        old_rows[record["teamId"]].append(record)
    prior_pages = {}
    failed = set()
    expected = {c.title(2026) for c in CLUBS.values()} | {f"{p} 2025-2026" for p in PRIOR_PAGES}
    if len(pages) != len(expected) or {p["title"] for p in pages} != expected:
        raise ValueError("Missing, duplicate or unexpected Italian club page")
    for page in sorted(pages, key=lambda p: p["title"]):
        title = page["title"]
        base, season = title.rsplit(" ", 1)
        team = PRIOR_PAGES[base]
        rev = (page.get("revisions") or [{}])[0]
        text = rev.get("slots", {}).get("main", {}).get("content") or ""
        current = season == "2026-2027"
        try:
            competition, rows = player_rows(text, team, include_squad=current, warnings=warnings)
            if current and (competition != "Serie A" or not any(r["apps"] is not None for r in rows)):
                raise ValueError("missing Serie A statistics")
            if not current and not rows and old_players.get("priorPages", {}).get(team, {}).get("rows"):
                raise ValueError("previously populated prior-season table is empty")
        except (ValueError, IndexError, KeyError) as exc:
            failed.add(team)
            if len(failed) > 3:
                raise ValueError("Player tables failed for more than three clubs") from exc
            if current and old_rows[team]:
                competition, rows = "Serie A", [r.copy() for r in old_rows[team]]
            elif not current and team in old_players.get("priorPages", {}):
                saved = old_players["priorPages"][team]
                competition, rows = saved["competition"], saved["rows"]
            else:
                raise ValueError(f"{title}: no prior player data for fallback") from exc
            warnings.append(f"{title}: retained previous player records ({exc})")
        sources.append(source(title, "https://it.wikipedia.org/wiki/" + quote(title.replace(" ", "_")),
                              "CC BY-SA 4.0", rev.get("timestamp")))
        if current:
            if competition != "Serie A":
                raise ValueError(f"{title}: expected Serie A statistics")
            teams.append(CLUBS[team].public())
            players.extend(rows)
            for box in match_boxes(text, team, warnings):
                boxes[box["id"]].append(box)
        else:
            prior_pages[team] = dict(competition=competition, rows=rows)
            if len(rows) < 18:
                warnings.append(f"{title}: only {len(rows)} prior-season player records")
            for row in rows:
                if row["apps"] is not None:
                    prior[row["target"]].append((competition, row))
    for p in players:
        if "target" not in p:
            continue  # A retained current record already contains its prior-season join.
        spells = prior.get(p.pop("target"), [])
        p["lastSeason"] = None
        if spells:
            active = [(c, r) for c, r in spells if r["apps"]] or spells
            labels = {c.split("+")[0] for c, r in active}
            if len(labels) == 1:
                p["lastSeason"] = dict(competition=labels.pop(), apps=sum(r["apps"] for _, r in active),
                                       goals=sum(r["goals"] for _, r in active))
            else:
                warnings.append(f"{p['id']}: prior appearances in multiple competitions")
    sources.append(source(league["title"], f"https://en.wikipedia.org/?oldid={league['revid']}", "CC BY-SA 4.0",
                          league.get("revisionTimestamp")))
    scores = grid(league["wikitext"], warnings)
    matches, history = [], []
    for (season, tier), raw in sorted(feeds.items()):
        rows = fixtures(raw)
        comp = "Serie A" if tier == 1 else "Serie B"
        sources.append(source(f"openfootball {comp} {season}", FEEDS[season, tier], "Public domain (CC0)"))
        if season == SEASON and tier == 1:
            ids = {r["id"] for r in rows}
            if scores.keys() - ids or boxes.keys() - ids or not scores:
                raise ValueError("Grid, Italian boxes or fixtures contain inconsistent match identities")
            for mid in sorted(ids - scores.keys()):
                warnings.append(f"{mid}: missing English grid cell")
            matches = [combine(r, scores.get(r["id"]), boxes[r["id"]], warnings) for r in rows]
        else:
            missing = [r["id"] for r in rows if r["score"] is None]
            if missing:
                warnings.append(f"{season} {comp}: {len(missing)} fixtures missing results: {', '.join(missing)}")
            history.append(dict(season=season, competition=comp, fixtures=len(rows), missingResults=len(missing),
                                results=[[r["date"], r["round"], r["home"], r["away"], *r["score"]]
                                         for r in sorted(rows, key=lambda r: (r["date"], r["id"])) if r["score"] is not None]))
    teams.sort(key=lambda t: t["id"])
    players.sort(key=lambda p: p["id"])
    matches.sort(key=lambda m: (m["matchday"], m["id"]))
    report = validate(teams, matches, players, previous, warnings)
    return {"season": dict(season=SEASON, sources=sources, teams=teams, matches=matches),
            "players": dict(players=players, priorPages=prior_pages), "history": dict(columns=["date", "round", "home", "away", "homeGoals", "awayGoals"],
                                                               seasons=history), "validation": report}


def encode(doc: dict) -> bytes:
    return (json.dumps(doc, ensure_ascii=False, separators=(",", ":"), allow_nan=False) + "\n").encode("utf-8")


@contextmanager
def publication_lock(out: Path):
    """The OS releases this advisory lock if the writer exits unexpectedly."""
    directory = out.parent / ".cache"
    directory.mkdir(parents=True, exist_ok=True)
    with (directory / f"{out.name}.lock").open("a+b") as lock:
        lock.seek(0)
        if os.name == "nt":
            import msvcrt
            msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        yield


def build(cache: Path, out: Path, offline: bool) -> bool:
    with publication_lock(out):
        return build_locked(cache, out, offline)


def build_locked(cache: Path, out: Path, offline: bool) -> bool:
    season_file = out / "season.json"
    old = json.loads(season_file.read_bytes()) if season_file.exists() else {}
    pf = out / "players.json"
    docs = documents(load(cache, offline), old, json.loads(pf.read_bytes()) if pf.exists() else {})
    docs["season"]["generatedAt"] = old.get("generatedAt")
    return publish(out, docs, timestamp=True)


def publish(out: Path, docs: dict[str, dict], timestamp: bool = False) -> bool:
    """Caller holds publication_lock for the complete read/compute/write cycle."""
    changed = {k for k, v in docs.items() if not (out / f"{k}.json").exists()
               or (out / f"{k}.json").read_bytes() != encode(v)}
    if not changed:
        return False
    if timestamp:
        docs["season"]["generatedAt"] = datetime.now(timezone.utc).isoformat(timespec="microseconds")
        changed.add("season")
    out.mkdir(parents=True, exist_ok=True)
    staged = {}
    backups = {}
    published = []
    try:
        for k in sorted(changed):
            with NamedTemporaryFile(dir=out, delete=False) as tmp:
                staged[k] = Path(tmp.name)
                tmp.write(encode(docs[k]))
                tmp.flush()
                os.fsync(tmp.fileno())
            dest = out / f"{k}.json"
            if dest.exists():
                with NamedTemporaryFile(dir=out, delete=False) as backup:
                    backups[k] = Path(backup.name)
                    backup.write(dest.read_bytes())
        for k in sorted(staged, key=lambda name: name == "season"):
            staged[k].replace(out / f"{k}.json")
            published.append(k)
    except OSError:
        for k in reversed(published):
            dest = out / f"{k}.json"
            if k in backups:
                backups.pop(k).replace(dest)
            else:
                dest.unlink()
        raise
    finally:
        for path in (*staged.values(), *backups.values()):
            path.unlink(missing_ok=True)
    return True


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    try:
        changed = build(ROOT / ".cache/raw", ROOT / "data", args.offline)
    except (ValueError, OSError, RuntimeError, KeyError) as exc:
        parser.exit(1, f"Build failed: {exc}\n")
    print("Updated data." if changed else "Data unchanged.")
