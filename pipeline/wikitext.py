"""Small scanner for balanced MediaWiki templates, links and their arguments."""
from collections.abc import Iterator
from dataclasses import dataclass
import re

TOKENS = re.compile(r"\{\{|\}\}|\[\[|\]\]")
OPEN = {"{{": "}}", "[[": "]]"}
NOISE = re.compile(r"<!--.*?-->|<ref\b[^>]*?/\s*>|<ref\b[^>]*>.*?</ref\s*>", re.I | re.S)


def split(text: str, separator: str = "|") -> list[str]:
    stack: list[str] = []
    parts = []
    start = 0
    for match in re.finditer(TOKENS.pattern + "|" + re.escape(separator), text):
        token = match[0]
        if token in OPEN:
            stack.append(OPEN[token])
        elif stack and stack[-1] == token:
            stack.pop()
        elif not stack and token == separator:
            parts.append(text[start:match.start()].strip())
            start = match.end()
    return parts + [text[start:].strip()]


@dataclass
class Template:
    name: str
    args: list[str]
    fields: dict[str, str]


def blocks(text: str, opening: str) -> Iterator[str]:
    stack: list[tuple[str, int]] = []
    for match in TOKENS.finditer(text):
        token = match[0]
        if token in OPEN:
            stack.append((token, match.end()))
        elif stack and OPEN[stack[-1][0]] == token:
            kind, start = stack.pop()
            if kind == opening:
                yield text[start:match.start()]


def templates(text: str, name: str) -> Iterator[Template]:
    for body in blocks(text, "{{"):
        if body.partition("|")[0].strip().casefold() != name.casefold():
            continue
        args, fields = [], {}
        for part in split(body)[1:]:
            pair = split(part, "=")
            if len(pair) > 1:
                fields[pair[0].casefold()] = "=".join(pair[1:])
            else:
                args.append(part)
        yield Template(name, args, fields)


def links(text: str) -> Iterator[tuple[str, str]]:
    for body in blocks(text, "[["):
        parts = split(body)
        yield parts[0], parts[-1]
