"""Check the complete season before any output is replaced."""
from .clubs import CLUBS
from .parse import score


def validate(teams: list[dict], matches: list[dict], players: list[dict],
             previous: dict, warnings: list[str]) -> dict:
    codes = {t["id"] for t in teams}
    if codes != CLUBS.keys() or len(teams) != 20:
        raise ValueError("Expected all 20 registered clubs")
    pairs = {f"{h}-{a}" for h in codes for a in codes if h != a}
    if {m["id"] for m in matches} != pairs or len(matches) != len(pairs):
        raise ValueError("Incomplete or duplicate double round-robin fixture list")
    if len({p["id"] for p in players}) != len(players):
        raise ValueError("Duplicate player ID")
    if any(p["teamId"] not in codes for p in players):
        raise ValueError("Unknown player team")
    checks = {c: dict(played=0, wins=0, draws=0, losses=0, points=0, gf=0, ga=0) for c in sorted(codes)}
    played = set()
    for m in matches:
        h, a = m["home"], m["away"]
        if m["id"] != f"{h}-{a}":
            raise ValueError(f"Inconsistent match identity: {m['id']}")
        hg, ag = m["homeGoals"], m["awayGoals"]
        if hg is None and ag is None:
            continue
        score([hg, ag])
        played.add(m["id"])
        for club, gf, ga in ((h, hg, ag), (a, ag, hg)):
            t = checks[club]
            t["played"] += 1
            t["gf"] += gf
            t["ga"] += ga
            t["wins" if gf > ga else "losses" if gf < ga else "draws"] += 1
            t["points"] += 3 if gf > ga else int(gf == ga)
    vanished = {m["id"] for m in previous.get("matches", []) if m["homeGoals"] is not None} - played
    if vanished:
        raise ValueError(f"Previously played matches vanished: {sorted(vanished)}")
    for club, t in checks.items():
        rows = [p for p in players if p["teamId"] == club]
        if not rows or all(p["apps"] is None for p in rows):
            raise ValueError(f"{club}: no player statistics")
        t.update(players=len(rows), withAppearance=sum((p["apps"] or 0) > 0 for p in rows),
                 appearances=sum(p["apps"] or 0 for p in rows), playerGoals=sum(p["goals"] or 0 for p in rows),
                 gkConceded=sum(p["conceded"] or 0 for p in rows), unknownPosition=sum(p["position"] is None for p in rows),
                 missingStats=sum(p["apps"] is None for p in rows))
        t["goalDifferenceUnattributed"] = t["gf"] - t["playerGoals"]
        t["appearancesInRange"] = 11 * t["played"] <= t["appearances"] <= 16 * t["played"]
        if t["goalDifferenceUnattributed"]:
            delta = t["goalDifferenceUnattributed"]
            note = "possible own goals or incomplete player data" if delta > 0 else "player total exceeds GF"
            warnings.append(f"{club}: GF minus recorded player goals = {delta} ({note})")
        if not t["appearancesInRange"]:
            warnings.append(f"{club}: appearances outside 11–16 per played match")
        if t["ga"] != t["gkConceded"]:
            warnings.append(f"{club}: GA {t['ga']}, recorded GK conceded {t['gkConceded']}")
        if t["unknownPosition"] or t["missingStats"]:
            warnings.append(f"{club}: {t['unknownPosition']} unknown positions, {t['missingStats']} squad players without statistics")
    return dict(totals=dict(teams=len(teams), matches=len(matches), played=len(played), players=len(players)),
                warnings=sorted(warnings), clubs=checks)
