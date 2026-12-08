"""The verse layouts (`lvo`, `bvo`) in Word, against a running stack: every verse of the document must be in the .docx.

    python ci/docx_verse.py --api http://localhost:5005 --files http://localhost:8089 --out DIR [--langs en,ceb] [--book luk] [--types ulb,tn,tq]

In these layouts each verse is a part of its own, `<span class="verse"><span class="verse">text</span></span>`, with no block element around it. The Word writer once dropped
text outside a block, so the file had the headings (`Luke 1:1`) and no Bible text at all, and no other check noticed: the chapter layouts carry the verses in a `p`. For each
language, each requested layout and each of the resource types the catalogue offers for the book, the docx is requested, the parts the writer was given (dumped by the worker,
DOC_JOBD_DUMP_PARTS) are read, and the text of every verse part (tags gone, white space collapsed) is looked for in the text of the .docx's paragraphs. The same dump is compared with the
Python generator by ci/docx_compare.py afterwards (the generator opens the same paragraph for such text). Exit 1 when a verse is missing from a docx, or when a request had no verse part
at all (nothing was proved).
mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import html
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import docx_check  # noqa: E402
import docx_real  # noqa: E402

LAYOUTS = ("lvo", "bvo")


def collapse(text: str) -> str:
    return " ".join(html.unescape(re.sub(r"<[^>]*>", " ", text)).split())


def verse_texts(parts: list[docx_real.JsonValue]) -> list[str]:
    """The text of every part that is a verse span with no block around it, in order (an empty verse is left out)."""
    out: list[str] = []
    for part in parts:
        content = part.get("content") if isinstance(part, dict) else None
        if isinstance(content, str) and content.startswith('<span class="verse">') and collapse(content):
            out.append(collapse(content))
    return out


def docx_text(doc: docx_check.Docx) -> str:
    """The text of the body's paragraphs, each one's runs joined and white space collapsed, paragraphs joined by a line feed."""
    w = docx_check.W
    lines = ["".join(t.text or "" for t in p.iter(f"{w}t")) for p in doc.paragraphs()]
    return "\n".join(" ".join(line.split()) for line in lines)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--api", default="http://localhost:5005")
    ap.add_argument("--files", default="http://localhost:8089")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--langs", default="en,ceb")
    ap.add_argument("--book", default="luk")
    ap.add_argument("--types", default="ulb,tn,tq", help="the resource types to put with the Bible (a type the catalogue does not offer for the language is left out)")
    a = ap.parse_args()
    wanted = a.types.split(",")
    failed = 0
    lines: list[str] = ["| language | layout | resources | verse parts | verses in the docx | missing |", "|---|---|---|---:|---:|---:|"]
    for lang in a.langs.split(","):
        offered = docx_real.resource_types(a.api, lang, a.book)
        types = [t for t in wanted if t in offered]
        if "ulb" not in types:
            print(f"{lang}: the catalogue offers no Bible for {a.book}: skipped", flush=True)
            continue
        for layout in LAYOUTS:
            out: Path = a.out / f"{lang}-{layout}"
            out.mkdir(parents=True, exist_ok=True)
            body: dict[str, docx_real.JsonValue] = {
                "email_address": None, "assembly_strategy_kind": layout, "assembly_layout_kind": "1c",
                "generate_pdf": False, "generate_epub": False, "generate_docx": True,
                "resource_requests": [{"lang_code": lang, "resource_type": t, "book_code": a.book} for t in types],
            }
            key = docx_real.request_docx(a.api, a.files, body, ("docx",), out, "new")
            job = json.loads(docx_real.dumped_job(a.files, key, out).read_text(encoding="utf-8"))
            verses = verse_texts(job["parts"])
            text = docx_text(docx_check.Docx.open(out / "new.docx"))
            missing = [v for v in verses if v not in text]
            lines.append(f"| {lang} | {layout} | {'+'.join(types)} | {len(verses)} | {len(verses) - len(missing)} | {len(missing)} |")
            if not verses:
                print(f"FAIL {lang} {layout}: no verse part in the writer's input, nothing proved", flush=True)
                failed += 1
            for v in missing[:5]:
                print(f"FAIL {lang} {layout}: verse text not in the docx: {v[:100]!r}", flush=True)
            failed += 1 if missing else 0
    report = "\n".join(lines)
    print(report, flush=True)
    (a.out / "summary.md").write_text(report + "\n", encoding="utf-8")
    if not failed and len(lines) <= 2:
        print("FAIL: no language was checked", flush=True)
        return 1
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
