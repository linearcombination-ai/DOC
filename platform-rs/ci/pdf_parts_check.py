"""The look's HTML, the HTML the PDF is made from, checked for the class of bug that lost 625 of es-419's Translation Words entries in the Word file (data/doc-rs-tw-wrong-link-target/report.md).

    python ci/pdf_parts_check.py LOOK.html [WEB.html]          # LOOK.html: `<key>.look.html` (or the parts joined), WEB.html: the web HTML of the same request, before the look

The other checks of the class run on the web HTML (before the look: `docx_check.tw_link_targets_html`) and on the Word file (`tw_link_targets`, `tw_entries_in_docx`); the PDF is made from the
look's parts, which neither reads, so a malformed id the look writes (`<h2 id="es-419-groan>Gemido</h2>`: the quote never closed) was not seen there. This is the same check on the look's HTML:

  * `quotes_balanced`: every tag has its quotes closed before its `>` (and no `<` inside it): an attribute whose quote never closes runs into the next tag, and an engine reads the rest of the
    document as that tag's attributes (the entry is gone, or its id is on another heading);
  * `look_link_targets`: every word link of a list (`<p class="tw-list">`) goes to an id that is defined exactly once, whose heading is the link's word (case and accents folded, the article's
    alternates `A, B` accepted, as `docx_check.link_matches_entry`), and no id has white space in it;
  * `entries_present`: every entry the web HTML has (a heading with an id, `docx_check._Entries`) is an entry heading of the look's HTML (by its text, as many times).

`check(look_html, web_html)` returns the problems of the three. Exit 1 when there is one. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import json
import re
import sys
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import docx_check  # noqa: E402

RAW_TEXT = re.compile(r"<(script|style)\b.*?</\1\s*>|<!--.*?-->", re.DOTALL | re.IGNORECASE)
TAG_START = re.compile(r"<[A-Za-z]")
MAX_PROBLEMS = 20


def excerpt(text: str, width: int = 70) -> str:
    flat = " ".join(text.split())
    return flat[:width] + (" ..." if len(flat) > width else "")


def quotes_balanced(html: str) -> list[str]:
    """Every tag of the document has its quotes closed before its first `>`, and no `<` inside it. Style, script and comments are not read (a selector has `>`). The text between a `<` and the first
    `>` after it is the tag; a legitimate attribute value never has a `>` in it (the look escapes it)."""
    plain = RAW_TEXT.sub(lambda m: " " * len(m.group(0)), html)  # same length: the excerpts point into the document
    problems: list[str] = []
    for m in TAG_START.finditer(plain):
        start = m.start()
        end = plain.find(">", start)
        tag = plain[start + 1 : end] if end >= 0 else plain[start + 1 :]
        if end < 0:
            problems.append(f"a tag that is never closed: {excerpt(plain[start:])}")
            continue
        quote = ""
        for c in tag:
            if quote:
                quote = "" if c == quote else quote
            elif c in "\"'":
                quote = c
        if quote:
            problems.append(f"a tag whose quote never closes: {excerpt(plain[start : end + 1])}")
        elif "<" in tag:
            problems.append(f"a tag with a `<` inside it: {excerpt(plain[start : end + 1])}")
    return problems


class _Ids(docx_check._Entries):  # noqa: SLF001 (the checker's own reader, extended with a count of every id)
    def __init__(self) -> None:
        super().__init__()
        self.ids: Counter[str] = Counter()

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        for k, v in attrs:
            if k == "id" and v is not None:
                self.ids[v] += 1
        super().handle_starttag(tag, attrs)


def look_link_targets(html: str) -> list[str]:
    """Every list link goes to an id defined once whose heading is the link's word; no id has white space (`docx_check.tw_link_targets_html` for the heading, and the counts)."""
    parsed = _Ids()
    parsed.feed(html)
    problems = list(docx_check.tw_link_targets_html(html))
    for target, word in parsed.links:
        if target.startswith("use-"):
            continue
        n = parsed.ids.get(target, 0)
        if n > 1:
            problems.append(f"the link {word!r} goes to #{target}, which is defined {n} times")
    problems += [f"the id {ident!r} has white space in it" for ident in parsed.ids if re.search(r"\s", ident)]
    return problems


def entry_texts(html: str) -> list[str]:
    parsed = docx_check._Entries()  # noqa: SLF001
    parsed.feed(html)
    return [text for _, text in parsed.entries]


def entries_present(look_html: str, web_html: str) -> list[str]:
    """Every entry of the web HTML is an entry heading of the look's HTML, as many times as the web HTML has it."""
    have = Counter(entry_texts(look_html))
    problems: list[str] = []
    for text in entry_texts(web_html):
        if have[text] > 0:
            have[text] -= 1
        else:
            problems.append(f"the entry {text!r} of the web HTML is not an entry of the look's HTML")
    return problems


def job_parts_html(job: Path) -> str:
    """The look's parts of a kept docx job (`<key>.docx-job.json`, the writer's input, the parts the PDF is made from) joined as the PDF's body is."""
    raw: object = json.loads(job.read_text(encoding="utf-8"))
    parts = raw.get("parts") if isinstance(raw, dict) else None
    if not isinstance(parts, list):
        raise ValueError(f"{job}: no `parts` list")
    return "".join(str(p["content"]) for p in parts if isinstance(p, dict) and isinstance(p.get("content"), str))


def check(look_html: str, web_html: str | None = None) -> list[str]:
    """The problems of the three checks, each with its name in front; the entries are compared only when the web HTML is given."""
    problems = [f"quotes: {p}" for p in quotes_balanced(look_html)] + [f"list links: {p}" for p in look_link_targets(look_html)]
    if web_html is not None:
        problems += [f"entries: {p}" for p in entries_present(look_html, web_html)]
    return problems


def main(argv: list[str]) -> int:
    if not 1 <= len(argv) <= 2:
        print(__doc__)
        return 2
    look = Path(argv[0]).read_text(encoding="utf-8", errors="replace")
    web = Path(argv[1]).read_text(encoding="utf-8", errors="replace") if len(argv) == 2 else None
    problems = check(look, web)
    entries = len(entry_texts(look))
    print(f"{entries} entries in the look's HTML" + (f", {len(entry_texts(web))} in the web HTML" if web is not None else "") + f": {len(problems)} problems")
    for p in problems[:MAX_PROBLEMS]:
        print("  ", p)
    return 1 if problems else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
