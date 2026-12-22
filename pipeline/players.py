"""League-only player records from the statistics and squad templates."""
from collections import defaultdict
import re
import unicodedata

from .wikitext import NOISE, links, templates


def plain(name: str) -> str:
    return re.sub(r"\s+\([^()]*\)$", "", name).strip()


def key(name: str) -> str:
    return "".join(c for c in unicodedata.normalize("NFKD", name.casefold()) if c.isalnum())


def squad_index(text: str) -> tuple[dict, dict]:
    exact, aliases = {}, defaultdict(set)
    for row in templates(text, "Calciatore in rosa"):
        fields = row.fields
        raw = fields["nome"].replace("''", "").strip()
        target, display = next(links(raw), (raw, raw))
        number = fields.get("n", "").strip("' ")
        roles = {"P": "GK", "D": "DF", "C": "MF", "A": "FW", **{r: r for r in ("GK", "DF", "MF", "FW")}}
        exact[target] = dict(position=roles.get(fields.get("ruolo")),
            leftClub="''" in fields["nome"], nationality=fields.get("nazione") or None,
            number=int(number) if number.isdecimal() else None)
        for alias in (target, display, plain(target)):
            aliases[key(alias)].add(target)
            first, _, rest = alias.partition(" ")
            if rest:
                aliases[key(first[0] + rest)].add(target)
    return exact, aliases


def player_rows(text: str, team: str, include_squad: bool = False,
                warnings: list[str] | None = None) -> tuple[str, list[dict]]:
    text = NOISE.sub("", text)
    squad, aliases = squad_index(text)
    table, = templates(text, "Statistiche dei giocatori")
    groups = [(int(k.removeprefix("competizione")), v) for k, v in table.fields.items()
              if re.fullmatch(r"competizione\d+", k) and re.fullmatch(r"Serie [AB](?:\+play-off)?", v)]
    (group, competition), = groups
    offset = 4 * (group - 1)
    players = []
    joined = set()
    unmatched = []
    for row in table.args:
        if not row:
            continue
        name, = templates(row, "Sortname")
        stats, = templates(row, "Sommastat")
        parts = [s.replace("''", "").strip() for s in name.args]
        target = parts[2] if len(parts) >= 3 and parts[2] else " ".join(parts[:2])
        display = plain(target)
        member = target
        if member not in squad:
            candidates = aliases.get(key(target), set())
            if not candidates and "(" not in target:
                candidates = aliases.get(key(" ".join(parts[:2])), set())
            if len(candidates) == 1:
                member, = candidates
                if len(parts) < 3:
                    target = member
                    display = plain(target)
        raw = stats.args[offset:offset + 4]
        apps, goals, yellow, red = [0 if x == "-" else int(x) for x in raw]
        if min(apps, yellow, red) < 0:
            raise ValueError(f"Negative player count: {team} {target}")
        joined.add(member)
        if member not in squad:
            unmatched.append(target)
        metadata = squad.get(member, dict(position=None, nationality=None, number=None)).copy()
        departed = metadata.pop("leftClub", False) or "''" in row
        conceded = None
        if raw[1].startswith("-") and raw[1] != "-":
            conceded = -goals
            goals = 0
            metadata["position"] = metadata["position"] or "GK"
        elif metadata["position"] == "GK":
            conceded = 0
        # An unlinked initial and surname alone cannot identify a transfer between clubs.
        identity = f"{team}:{target}" if member not in squad and len(parts) < 3 and "." in parts[0] else target
        players.append(dict(target=identity, id=f"{team}:{target.replace(' ', '_')}", name=display,
                            teamId=team, **metadata, leftClub=departed, apps=apps, goals=goals,
                            conceded=conceded, yellow=yellow, red=red))
        if member in squad and member != target:
            players[-1]["squadTarget"] = member
    if include_squad:
        if warnings is not None and unmatched:
            warnings.append(f"{team}: {len(unmatched)} statistics rows without a squad match: {', '.join(unmatched)}")
        for target in sorted(squad.keys() - joined):
            players.append(dict(target=target, id=f"{team}:{target.replace(' ', '_')}", name=plain(target),
                                teamId=team, **squad[target], apps=None, goals=None, conceded=None,
                                yellow=None, red=None))
    unique = {}
    for p in players:
        target = p["target"]
        if target in unique:
            old = unique[target]
            if warnings is not None:
                warnings.append(f"{team} {target}: duplicate statistics rows "
                                f"({old['apps']} apps/{old['goals']} goals and "
                                f"{p['apps']} apps/{p['goals']} goals), totals unknown")
            old.update(dict.fromkeys(("apps", "goals", "yellow", "red", "conceded")))
        else:
            unique[target] = p
    return competition, list(unique.values())
