#!/usr/bin/env python3
"""What Python DOC makes of a USFM file with footnotes: the real .NET sidecar's HTML for each chapter, then DOC's own `clean_chapter_html` and `split_into_verses`.

    python3 -I scripts/notes_python.py http://127.0.0.1:5113 fixtures/notes/luk-1-2.usfm fixtures/notes/python

DOC calls the sidecar once per chapter (`usfm_book_content`), so each `\\c` chunk is sent on its own, after the `\\id` line, and its footnote ids start at 1 again. The sidecar is
`dotnet/USFMParserApi` (a local process, not a container). `clean_chapter_html` and `split_into_verses` are taken from `backend/doc/domain/parsing.py` by parsing the file
(the module imports packages this script does not need), so what runs is DOC's code as it is on this branch. Writes, for `NAME.usfm` and chapter N:
`NAME.chN.html` (the cleaned chapter, `USFMChapter.content`) and `NAME.chN.verses.json` (`[[label, html], ...]`, `USFMChapter.verses`).
No `typing.Any`.
"""

from __future__ import annotations

import ast
import json
import re
import sys
import urllib.request
from pathlib import Path
from re import DOTALL, match, split as re_split, sub
from typing import Callable, Optional, Sequence

from bs4 import BeautifulSoup

PARSING = Path(__file__).resolve().parents[2] / "backend" / "doc" / "domain" / "parsing.py"
WANTED = {"_normalize_verse_interior", "_remove_empty_elements", "clean_chapter_html", "split_into_verses"}


def load_parsing() -> dict[str, Callable[..., object]]:
    tree = ast.parse(PARSING.read_text(encoding="utf-8"))
    ns: dict[str, object] = {
        "sub": sub, "match": match, "re_split": re_split, "DOTALL": DOTALL, "BeautifulSoup": BeautifulSoup,
        "Optional": Optional, "Sequence": Sequence, "VerseRef": str,
    }
    for node in tree.body:
        if isinstance(node, ast.FunctionDef) and node.name in WANTED:
            exec(compile(ast.Module(body=[node], type_ignores=[]), str(PARSING), "exec"), ns)
    return {name: fn for name, fn in ns.items() if name in WANTED and callable(fn)}


def sidecar(url: str, usfm: str, work: Path) -> str:
    src, out = work / "in.usfm", work / "out.html"
    src.write_text(usfm, encoding="utf-8")
    req = urllib.request.Request(
        f"{url}/api/converter/convert",
        data=json.dumps({"InputFile": str(src), "OutputFile": str(out)}).encode(),
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(req) as r:
        r.read()
    return out.read_text(encoding="utf-8")


def chapters(usfm: str) -> list[tuple[int, str]]:
    head = next((line for line in usfm.splitlines() if line.startswith("\\id")), "\\id XXX")
    parts = re_split(r"(?m)^(?=\\c )", usfm)
    out: list[tuple[int, str]] = []
    for part in parts:
        m = match(r"\\c\s+(\d+)", part)
        if m:
            out.append((int(m.group(1)), f"{head}\n{part}"))
    return out


def main(argv: list[str]) -> int:
    url, src, dest = argv[0], Path(argv[1]), Path(argv[2])
    fns = load_parsing()
    clean, split = fns["clean_chapter_html"], fns["split_into_verses"]
    work = (dest / ".work").resolve()
    work.mkdir(parents=True, exist_ok=True)
    for number, chunk in chapters(src.read_text(encoding="utf-8")):
        html = sidecar(url, chunk, work)
        cleaned = clean(html)
        assert isinstance(cleaned, str)
        verses = split(cleaned)
        assert isinstance(verses, dict)
        (dest / f"{src.stem}.ch{number}.html").write_text(cleaned, encoding="utf-8")
        (dest / f"{src.stem}.ch{number}.verses.json").write_text(json.dumps(list(verses.items()), ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        print(f"{src.stem} chapter {number}: {len(cleaned)} bytes, {len(verses)} verses")
    for f in work.iterdir():
        f.unlink()
    work.rmdir()
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
