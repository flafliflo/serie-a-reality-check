"""Serial input loading. Offline mode only reads the immutable sample cache."""
from collections.abc import Callable
from datetime import datetime, timezone
from email.utils import parsedate_to_datetime
from pathlib import Path
import json
import time
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import Request, urlopen

from .clubs import CLUBS, PRIOR_PAGES

AGENT = "serie-a-reality-check/1.0 (open-source static site)"
IT = "https://it.wikipedia.org/w/api.php"
EN = "https://en.wikipedia.org/w/api.php"
FEEDS = {(f"{year}-{str(year + 1)[-2:]}", tier):
         f"https://raw.githubusercontent.com/openfootball/football.json/master/{year}-{str(year + 1)[-2:]}/it.{tier}.json"
         for tier in (1, 2) for year in (range(2021, 2027) if tier == 1 else range(2024, 2026))}


def delay(header: str | None, attempt: int) -> float:
    if header:
        try:
            return max(0, float(header))
        except ValueError:
            return max(0, (parsedate_to_datetime(header) - datetime.now(timezone.utc)).total_seconds())
    return 2 ** attempt


def request(url: str, params: dict | None = None, transport: Callable = urlopen,
            sleep: Callable = time.sleep) -> dict:
    body = urlencode(dict(params, format="json", formatversion=2, maxlag=5)).encode() if params else None
    req = Request(url, data=body, headers={"User-Agent": AGENT})
    for attempt in range(3):
        retry_after = None
        try:
            with transport(req, timeout=30) as response:
                retry_after = response.headers.get("Retry-After")
                payload = json.load(response)
            error = payload.get("error")
            if not error:
                return payload
            if error.get("code") not in {"maxlag", "ratelimited", "readonly"}:
                raise ValueError(f"{url}: {error}")
            reason = str(error)
        except HTTPError as exc:
            exc.close()
            if exc.code != 429 and exc.code < 500:
                raise
            reason, retry_after = str(exc), exc.headers.get("Retry-After")
        except (URLError, TimeoutError, ConnectionError) as exc:
            reason = str(exc)
        if attempt < 2:
            sleep(delay(retry_after, attempt))
    raise RuntimeError(f"{url}: failed after three attempts: {reason}")


def italian(titles: list[str], get: Callable = request) -> dict:
    pages = {}
    pending = titles
    while pending:
        params = dict(action="query", prop="revisions", rvprop="content|timestamp", rvslots="main",
                      titles="|".join(pending))
        seen = set()
        before = len(pages)
        while True:
            payload = get(IT, params)
            for page in payload["query"]["pages"]:
                title = page["title"]
                if title not in titles or "missing" in page:
                    raise ValueError(f"Unexpected or missing Italian page: {title}")
                if page.get("revisions") and "content" in page["revisions"][0]["slots"]["main"]:
                    pages[title] = page
            cursor = payload.get("continue")
            if not cursor:
                break
            token = tuple(sorted(cursor.items()))
            if token in seen:
                raise ValueError("Repeated MediaWiki continuation")
            seen.add(token)
            params.update(cursor)
        pending = [t for t in titles if t not in pages]
        if len(pages) == before:
            raise ValueError(f"Truncated Italian batch: {pending}")
    return {"query": {"pages": list(pages.values())}}


def load(cache: Path, offline: bool) -> tuple[list[dict], dict, dict]:
    def read(name: str) -> dict:
        data = json.loads((cache / (name + ".json")).read_bytes())
        if "error" in data or "continue" in data:
            raise ValueError(f"Incomplete cached response: {name}")
        return data

    if offline:
        pages = [p for season in ("2025-26", "2026-27")
                 for p in read("it_clubs_" + season)["query"]["pages"]]
        league = read("en_league_2026-27")["parse"]
    else:
        titles = [f"{page} 2025-2026" for page in PRIOR_PAGES] + [c.title(2026) for c in CLUBS.values()]
        pages = italian(titles)["query"]["pages"]
        english = request(EN, dict(action="query", titles="2026–27 Serie A", prop="revisions",
                                   rvslots="main", rvprop="ids|timestamp|content", redirects=1))
        if "continue" in english:
            raise ValueError("Incomplete English league revision")
        page, = english["query"]["pages"]
        revision, = page["revisions"]
        league = dict(title=page["title"], revid=revision["revid"], revisionTimestamp=revision["timestamp"],
                      wikitext=revision["slots"]["main"]["content"])
    feeds = {key: read(f"openfootball_it{key[1]}_{key[0]}") if offline else request(url)
             for key, url in FEEDS.items()}
    return pages, league, feeds
