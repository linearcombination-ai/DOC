"""Write (or with --check, verify) the golden files the Rust `doc-look` crate is tested against: what the Python generator makes today.

The Python style table (`python/docx/profile_look.py`) and its emitters (`style_table.py`, `pdf_look.py`) are the specification until the Python path is
deleted: this script runs them and stores the result under crates/doc-look/tests/golden/, and the Rust tests compare their own output with those files.
CI runs it with --check, so the goldens cannot drift from the Python (and the Python cannot drift from the goldens). It also checks that the two
images copied into the crate are the Python's own bytes.
mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import json
import sys
from dataclasses import asdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "python" / "docx")]

import base_docx  # noqa: E402
import pdf_look  # noqa: E402
from profile_look import LOOK  # noqa: E402
from style_table import css as style_css  # noqa: E402
from style_table import numbering_xml, styles_xml  # noqa: E402

GOLDEN = ROOT / "crates" / "doc-look" / "tests" / "golden"
ASSETS = ROOT / "crates" / "doc-look" / "assets"

# the body the document goldens wrap: the proposed look's markup (what the interleaver writes), a link and an entity
BODY: list[str] = [
    '<h1 class="resource-title">Unlocked Literal Bible</h1><p class="line-space"></p>',
    '<p class="ulb-chapter-num">1</p><p class="ulb-text"><sup class="vn">1</sup>In the beginning &amp; so on <a href="#x">link</a></p>',
    '<h4 class="tn-note">Note</h4><p class="indented">Indented</p><ul><li class="bullet-3">b</li></ul>',
]


# a body that opens with a book name and then the resource title (the real documents' start): the headings of the run set no resource, the front matter presets the last one
RUN_BODY: list[str] = [
    '<h1 class="resource-title">Lucas</h1><p class="line-space"></p><h1 class="resource-title">Unlocked Literal Bible &amp; more</h1>',
    '<p class="ulb-chapter-num">1</p><p class="ulb-text"><sup class="vn">1</sup>In the beginning</p>',
    '<p class="line-space"></p><h1 class="resource-title">Translation Notes</h1>',
]

# the footer's "Generated on ..." line as printed (the Rust side is given the same text)
GENERATED = 'Generated on 2026-12-08 09:05:07 "x"'


def look_json() -> str:
    d = asdict(LOOK)
    d["license"] = [list(x) for x in base_docx.LICENSE]
    return json.dumps(d, indent=1, ensure_ascii=False) + "\n"


def files() -> dict[str, str]:
    body = "".join(BODY)
    return {
        "look.json": look_json(),
        "styles.xml": styles_xml(LOOK),
        "numbering.xml": numbering_xml(),
        "css-style.css": style_css(LOOK),
        "css-look.css": pdf_look.look_css(),
        "css-page-luk.css": pdf_look.page_css("luk"),
        "css-page-quote.css": pdf_look.page_css('Tit "us" \\ one\ntwo'),
        "css-page-generated.css": pdf_look.page_css("luk", GENERATED),
        "front-matter.html": pdf_look.front_matter("Cebuano (Cebuano): ULB for Luke & <John>", "Lucas 'x'", 2026),
        "front-matter-one.html": pdf_look.front_matter("", "Only second", 2026),
        "html-pdf-1c.html": pdf_look.pdf_document(body, "luk", "Cebuano: ULB <1>", 'Lucas & "Juan"', 2026),
        "html-pdf-1c-notitle.html": pdf_look.pdf_document(body, "", "", "", 2026),
        "html-pdf-run.html": pdf_look.pdf_document("".join(RUN_BODY), "luk", "Cebuano: ULB <1>", 'Lucas & "Juan"', 2026),
        "html-pdf-1c-generated.html": pdf_look.pdf_document(body, "luk", "Cebuano: ULB <1>", 'Lucas & "Juan"', 2026, GENERATED),
    }


def assets_differ() -> list[str]:
    bad: list[str] = []
    for name in ("image1.png", "image2.png"):
        src, copy = ROOT / "python" / "docx" / "media" / name, ASSETS / name
        if not copy.exists() or copy.read_bytes() != src.read_bytes():
            bad.append(f"{copy.relative_to(ROOT)} is not a byte copy of {src.relative_to(ROOT)}")
    return bad


def main(argv: list[str]) -> int:
    check = "--check" in argv
    produced = files()
    bad = assets_differ()
    for name, text in produced.items():
        path = GOLDEN / name
        if check:
            if not path.exists() or path.read_text(encoding="utf-8") != text:
                bad.append(f"{path.relative_to(ROOT)} differs from what the Python makes")
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
    if check:
        bad.extend(f"{GOLDEN.relative_to(ROOT)}/{p.name} is not produced by this script" for p in sorted(GOLDEN.glob("*")) if p.name not in produced)
    for line in bad:
        print(line)
    if not check:
        print(f"wrote {len(produced)} goldens to {GOLDEN}")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
