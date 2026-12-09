"""Two things a document can get wrong that the ceb + en all-types document does not show, against a running stack: the look of the Translation Notes, and a document of Translation Words only.

    python ci/docx_looks.py --api http://localhost:5005 --files http://localhost:8089 --out DIR [--langs en,ceb] [--book luk]

For each language and the types the catalogue offers for the book, with the product's own settings (`xref_links` on, the default; link mode for Translation Words):
  * Translation Notes alone, and the Bible with them: `docx_check.tn_look` (the verse reference is a Heading 2, the note title a Heading 4, the note text Indented definition text,
    no Heading 5), with the notes' two introduction switches on and with both off; and `docx_check.chapter_field` on every document below (the running header has the chapter
    field, a STYLEREF to "ULB Chapter Number", if and only if the document has a Bible chapter paragraph: a document with no Bible has none, or Word prints "Error! No text of
    specified style in document." on every page; the Bible with notes is the control that has it); The look was missing in every such document once (the verse heading carried an `id` the look did
    not read), and the other checks of the docx job do not look at heading levels of the notes;
  * Translation Words with the definitions included (`tw_mode` include_used with the Bible, include for the words alone): `docx_check.tw_definitions` (the block is a Heading 1 that
    starts a page when something comes before it, each entry a Heading 2, the sections Heading 4, bullets in the list style, no Heading 3: the look a Words-only request used to lack),
    and the same look for the two requests (the number of entries differs: the words used, and all of them);
  * Translation Words alone: `docx_check.tw_link_page` (not empty: a Heading 1 and the link to the language's Translation Words, its address printed), and the same in the HTML the job
    makes for the web (`/documents`): a heading and the link.
Exit 1 when a check fails or when nothing was checked. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import docx_check  # noqa: E402
import docx_real  # noqa: E402

BIEL = "https://bibleineverylanguage.org/resources/languages/{lang}?resource-type=tw"


def body(lang: str, book: str, types: list[str], **options: docx_real.JsonValue) -> dict[str, docx_real.JsonValue]:
    requests: list[docx_real.JsonValue] = [{"lang_code": lang, "resource_type": t, "book_code": book} for t in types]
    return {"email_address": None, "assembly_strategy_kind": "lbo", "assembly_layout_kind": "1c", "generate_pdf": False, "generate_epub": False, "generate_docx": True,
            "resource_requests": requests, **options}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--api", default="http://localhost:5005")
    ap.add_argument("--files", default="http://localhost:8089")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--langs", default="en,ceb")
    ap.add_argument("--book", default="luk")
    a = ap.parse_args()
    out: Path = a.out
    out.mkdir(parents=True, exist_ok=True)
    lines = ["| language | request | check | result |", "|---|---|---|---|"]
    failures = checked = 0

    def record(lang: str, what: str, check: str, problems: list[str]) -> None:
        nonlocal failures, checked
        checked += 1
        failures += bool(problems)
        lines.append(f"| {lang} | {what} | {check} | {'PASS' if not problems else 'FAIL: ' + '; '.join(problems)[:200]} |")
        print(lines[-1], flush=True)

    for lang in a.langs.split(","):
        offered = docx_real.resource_types(a.api, lang, a.book)
        if "tn" in offered:
            for types in (["tn"], ["ulb", "tn"] if "ulb" in offered else []):
                for book_intro, chapter_intro in ((True, True), (False, False)):
                    if not types:
                        continue
                    stem = f"{lang}-{'+'.join(types)}-intro{int(book_intro)}{int(chapter_intro)}"
                    request = body(lang, a.book, types, show_tn_book_intro=book_intro, show_tn_chapter_intro=chapter_intro)
                    docx_real.request_docx(a.api, a.files, request, ("docx",), out, stem)
                    doc = docx_check.Docx.open(out / f"{stem}.docx")
                    what = f"{'+'.join(types)}, book intro {'on' if book_intro else 'off'}, chapter intro {'on' if chapter_intro else 'off'}"
                    record(lang, what, "tn_look", docx_check.tn_look(doc))
                    record(lang, what, "chapter_field", docx_check.chapter_field(doc))
        if "tw" in offered:
            url = BIEL.format(lang=lang)
            stem = f"{lang}-tw"
            docx_real.request_docx(a.api, a.files, body(lang, a.book, ["tw"]), ("docx",), out, stem)
            doc = docx_check.Docx.open(out / f"{stem}.docx")
            record(lang, "tw only, link mode", "tw_link_page", docx_check.tw_link_page(doc, url))
            record(lang, "tw only, link mode", "chapter_field", docx_check.chapter_field(doc))
            docx_real.request_docx(a.api, a.files, {**body(lang, a.book, ["tw"]), "generate_docx": False}, ("html",), out, f"{stem}-web", path="/documents")
            html = (out / f"{stem}-web.html").read_text(encoding="utf-8", errors="replace")
            record(lang, "tw only, link mode, the HTML", "heading and link", [] if f"href='{url}'" in html or f'href="{url}"' in html else [f"no link to {url} in the HTML"])
            # the definitions in the document: the words alone give every entry, with the Bible the words of the chosen book
            stem = f"{lang}-tw-include"
            docx_real.request_docx(a.api, a.files, body(lang, a.book, ["tw"], tw_mode="include"), ("docx",), out, stem)
            doc = docx_check.Docx.open(out / f"{stem}.docx")
            record(lang, "tw only, include", "tw_definitions", docx_check.tw_definitions(doc, page_break=False))
            print(f"  styles of the block ({lang}, tw only, include): {docx_check.tw_block_styles(doc)}", flush=True)
            if "ulb" in offered:
                stem = f"{lang}-ulb+tw-include_used"
                docx_real.request_docx(a.api, a.files, body(lang, a.book, ["ulb", "tw"], tw_mode="include_used"), ("docx",), out, stem)
                doc = docx_check.Docx.open(out / f"{stem}.docx")
                record(lang, "ulb + tw, include_used", "tw_definitions", docx_check.tw_definitions(doc, page_break=True))
                print(f"  styles of the block ({lang}, ulb + tw, include_used): {docx_check.tw_block_styles(doc)}", flush=True)
                record(lang, "ulb + tw, include_used", "chapter_field", docx_check.chapter_field(doc))
    (out / "summary.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{checked} checks, {failures} failed")
    return 1 if failures or not checked else 0


if __name__ == "__main__":
    raise SystemExit(main())
