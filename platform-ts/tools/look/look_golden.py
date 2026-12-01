"""Write (or with --check, verify) the golden files the Rust `doc-look` crate is tested against: what the Python generator makes today.

The Python style table (`python/docxgen/profile_look.py`) and its emitters are the specification until the Python path is deleted: this script runs
them and stores the result under core/crates/doc-look/tests/golden/, and the Rust tests compare their own output with those files. CI runs it with
--check, so the goldens cannot drift from the Python (and the Python cannot drift from the goldens). Also checks that the binary assets and the two
header templates copied into the crate are the Python's own bytes.
mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import json
import sys
from dataclasses import asdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "python" / "docxgen")]

import base_docx  # noqa: E402
import docx_core  # noqa: E402
import pdf_look  # noqa: E402
from profile_look import LOOK  # noqa: E402
from style_table import css as style_css  # noqa: E402
from style_table import numbering_xml, styles_xml  # noqa: E402

GOLDEN = ROOT / "core" / "crates" / "doc-look" / "tests" / "golden"
ASSETS = ROOT / "core" / "crates" / "doc-look" / "assets"
TIMESTRING = "Tue Dec  1 14:03:22 2026"

# the body the document goldens wrap: the proposed look's markup (what the interleaver writes), a link, an entity and a separator request
BODY_PARTS: list[dict[str, object]] = [
    {"content": '<h1 class="resource-title">Unlocked Literal Bible</h1><p class="line-space"></p>', "use_section_visual_separator": True},
    {"content": '<p class="ulb-chapter-num">1</p><p class="ulb-text"><sup class="vn">1</sup>In the beginning &amp; so on <a href="#x">link</a></p>'},
    {"content": '<h4 class="tn-note">Note</h4><p class="indented">Indented</p><ul><li class="bullet-3">b</li></ul>', "use_section_visual_separator": False},
]


def look_json() -> str:
    d = asdict(LOOK)
    d["license"] = [list(x) for x in base_docx.LICENSE]
    return json.dumps(d, indent=1, ensure_ascii=False) + "\n"


def job(look: str, layout: str, title1: str, title2: str, book: str) -> docx_core.Job:
    return docx_core.Job(
        request_key="k",
        request_id="r",
        job_id="j",
        parts=BODY_PARTS,
        book=book,
        title1=title1,
        title2=title2,
        output=Path("out"),
        fmt="html",
        look=look,
        layout=layout,
    )


class _FixedNow:
    def ctime(self) -> str:
        return TIMESTRING


class _FixedDatetime:
    @staticmethod
    def now() -> _FixedNow:
        return _FixedNow()


def files() -> dict[str, str]:
    out: dict[str, str] = {
        "look.json": look_json(),
        "styles.xml": styles_xml(LOOK),
        "numbering.xml": numbering_xml(),
        "css-style.css": style_css(LOOK),
        "css-look.css": pdf_look.look_css(),
        "css-page-luk.css": pdf_look.page_css("luk"),
        "css-page-quote.css": pdf_look.page_css('Tit "us" \\ one\ntwo'),
        "front-matter.html": pdf_look.front_matter("Cebuano (Cebuano): ULB for Luke & <John>", "Lucas 'x'"),
        "front-matter-one.html": pdf_look.front_matter("", "Only second"),
    }
    setattr(docx_core, "datetime", _FixedDatetime)  # the doc look prints the time of the render: fix it
    for look in ("pdf", "proposed", "doc"):
        for layout in ("1c", "1c_c", "2c_sl_sr"):
            if look != "doc" and layout != "1c":
                continue
            out[f"html-{look}-{layout}.html"] = docx_core.html_document(job(look, layout, "Cebuano: ULB <1>", "Lucas & \"Juan\"", "luk"))
    out["html-doc-1c-notitle.html"] = docx_core.html_document(job("doc", "1c", "", "", "luk"))
    out["html-doc-1c-title1.html"] = docx_core.html_document(job("doc", "1c", "Only one", "", "luk"))
    out["html-pdf-1c-notitle.html"] = docx_core.html_document(job("pdf", "1c", "", "", ""))
    return out


def assets_differ() -> list[str]:
    bad: list[str] = []
    pairs = [
        (ROOT / "python" / "docxgen" / "media" / "image1.png", ASSETS / "image1.png"),
        (ROOT / "python" / "docxgen" / "media" / "image2.png", ASSETS / "image2.png"),
        (ROOT / "python" / "templates" / "html" / "header_enclosing.html", ASSETS / "header_enclosing.html"),
        (ROOT / "python" / "templates" / "html" / "header_compact_enclosing.html", ASSETS / "header_compact_enclosing.html"),
    ]
    for src, copy in pairs:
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
        extra = sorted(p.name for p in GOLDEN.glob("*") if p.name not in produced)
        bad.extend(f"{GOLDEN.relative_to(ROOT)}/{n} is not produced by this script" for n in extra)
    for line in bad:
        print(line)
    if not check:
        print(f"wrote {len(produced)} goldens to {GOLDEN}")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
