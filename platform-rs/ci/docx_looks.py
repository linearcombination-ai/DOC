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
    and the same look for the two requests (the number of entries differs: the words used, and all of them); and `docx_check.tw_backlinks` (every use link, the "Used in" of an
    entry, has its bookmark; no bookmark name over Word's 40 characters; each such paragraph is under a Heading 4 under the entry's Heading 2 and has at most 24 links; no Heading 3; a
    request with no Bible has none);
  * Translation Words alone with the definitions of the words used in the book (`include_used`) against all of them (`include`), in the Word file and in the PDF of each engine
    (WeasyPrint and Prince; `--pdf-langs`, English by default): the Word file has fewer entries (Heading 2) and each PDF fewer pages for the words used, the same book and the same
    words in every format (the PDF was once as long for the words used as for all of them: the job read no Bible text to choose the words from when none was printed);
  * Translation Words alone: `docx_check.tw_link_page` (not empty: a Heading 1 and the link to the language's Translation Words, its address printed), and the same in the HTML the job
    makes for the web (`/documents`): a heading and the link.
Exit 1 when a check fails or when nothing was checked. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
from collections.abc import Callable
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import docx_check  # noqa: E402
import docx_real  # noqa: E402
import pdf_parts_check  # noqa: E402

BIEL = "https://bibleineverylanguage.org/resources/languages/{lang}?resource-type=tw"


def pdf_pages(path: Path) -> int:
    """The number of pages of a PDF, as poppler's `pdfinfo` says (the docx job installs poppler-utils for the page report)."""
    answer = subprocess.run(["pdfinfo", str(path)], check=True, capture_output=True, text=True).stdout
    for line in answer.splitlines():
        if line.startswith("Pages:"):
            return int(line.split()[1])
    raise SystemExit(f"pdfinfo gave no page count for {path}")


def used_words_in_every_format(problems: list[str], entries: dict[str, int], pages: dict[tuple[str, str], int]) -> list[str]:
    """`entries`: the Word file's Heading 2 count by `tw_mode`; `pages`: the PDF's page count by (`tw_mode`, engine). The words of the book are fewer than all the words in each."""
    if not 0 < entries["include_used"] < entries["include"]:
        problems.append(f"Word: {entries['include_used']} entries for the words used, {entries['include']} for all of them (want fewer, and some)")
    for engine in sorted({e for _, e in pages}):
        used, every = pages[("include_used", engine)], pages[("include", engine)]
        if not 0 < used < every:
            problems.append(f"PDF ({engine}): {used} pages for the words used, {every} for all of them (want fewer)")
    return problems


def body(lang: str, book: str, types: list[str], **options: docx_real.JsonValue) -> dict[str, docx_real.JsonValue]:
    requests: list[docx_real.JsonValue] = [{"lang_code": lang, "resource_type": t, "book_code": book} for t in types]
    return {"email_address": None, "assembly_strategy_kind": "lbo", "assembly_layout_kind": "1c", "generate_pdf": False, "generate_epub": False, "generate_docx": True,
            "resource_requests": requests, **options}


def words_link_targets(a: argparse.Namespace, out: Path, record: Callable[[str, str, str, list[str]], None], lang: str, stem: str, request: dict[str, docx_real.JsonValue], what: str) -> None:
    """One request with the Translation Words definitions in the document (`tw_mode` include: every entry), as the Word file and as the PDF's HTML, and the class of check
    that a link goes to its own word: every link of a chapter's list goes to the entry of the same word in the Word file and in the HTML (`tw_link_targets`,
    `tw_link_targets_html`), and every entry the HTML has the Word file has too (`tw_entries_in_docx`); for hi and ru, whose Translation Words have `forsaken` in two folders, that the two words
    have two entries and each list link goes to its own (`tw_same_stem_entries`). The job the writer was given is kept beside the files
    (`DOC_JOBD_DUMP_PARTS`), so a failure can be run again on the same parts."""
    key = docx_real.request_docx(a.api, a.files, request, ("docx",), out, stem)
    job_path = out / f"{stem}.docx-job.json"
    try:
        job_path.write_bytes(docx_real.http(f"{a.files}/{key}.docx-job.json", timeout=300))
    except OSError as e:
        print(f"  (no docx job kept for {stem}: {e})", flush=True)
    doc = docx_check.Docx.open(out / f"{stem}.docx")
    docx_real.request_docx(a.api, a.files, {**request, "generate_docx": False}, ("html",), out, f"{stem}-web", path="/documents")
    html = (out / f"{stem}-web.html").read_text(encoding="utf-8", errors="replace")
    links_read, entries_read = docx_check.tw_html_counts(html)
    print(f"  {stem}: the web HTML has {entries_read} entries and {links_read} list links", flush=True)
    record(lang, what, "tw_link_targets", docx_check.tw_link_targets(doc))
    record(lang, what, "tw_link_targets (the HTML)", docx_check.tw_link_targets_html(html))
    record(lang, what, "tw_entries_in_docx", docx_check.tw_entries_in_docx(doc, html))
    record(lang, what, "links", docx_check.links(doc))
    # the PDF is made from the look's parts, the writer's input: the same class on them (quotes, list links to an id defined once, every entry of the web HTML)
    look = pdf_parts_check.job_parts_html(job_path) if job_path.is_file() else ""
    if look:
        record(lang, what, "the look's parts (what the PDF is made from)", pdf_parts_check.check(look, html))
    if not entries_read and "unusable by this system until translators fix the issue" in html:
        # DOC's own HTML (the Python's `check_content_for_issues`): a Bible with no verse in the HTML (ru's Luke has no text) turns the whole document into one notice, so the HTML checks read nothing
        # for it; the Word file and the look's parts have the entries and are checked
        print(f"  {stem}: the web HTML is DOC's notice about a Bible with no verse text (no entries): the HTML checks read nothing, the Word file and the look's parts are checked", flush=True)
    # hi and ru have `forsaken` in two folders (two words): two entries with two ids, and every list link goes to the entry of its own word (a language with no such pair has nothing to ask).
    # The ids and titles are read from the web HTML, or from the look's parts when the web HTML has no entry
    source = html if entries_read else look

    def say(line: str) -> None:
        print(f"  {line}", flush=True)

    for twin in [x for x in lang.split("+") if x in docx_check.SAME_STEM_ENTRIES]:
        record(lang, what, "tw_same_stem_entries (two folders, one stem)", docx_check.tw_same_stem_entries(doc, source, [twin], say))
        if look and source is not look:
            stem_of_pair, min_links = docx_check.SAME_STEM_ENTRIES[twin]
            record(lang, what, "tw_same_stem_entries in the look's parts", docx_check.tw_same_stem_html(look, twin, stem_of_pair, min_links, say))
    # a check that reads nothing passes: a document with entries and a Bible must have list links in the HTML
    requested = request.get("resource_requests")
    has_bible = isinstance(requested, list) and any(isinstance(r, dict) and r.get("resource_type") in ("ulb", "ult") for r in requested)
    if has_bible and entries_read and not links_read:
        record(lang, what, "the HTML check read list links", [f"the web HTML has {entries_read} entries and no list link the check could read"])


def captain_case(a: argparse.Namespace, out: Path, record: Callable[[str, str, str, list[str]], None], langs: list[str]) -> None:
    """The request the captain tested by hand: several languages, the Bible, the notes, the Translation Words with every definition, the commentary or the questions each
    language offers, interleaved by chapter, as a Word file (and its HTML)."""
    wanted = {"ulb": 0, "tn": 1, "tw": 2, "bc": 3, "tq": 4}
    requests: list[docx_real.JsonValue] = []
    for lang in langs:
        offered = docx_real.resource_types(a.api, lang, a.captain_book)
        print(f"  {lang} offers {offered} for {a.captain_book}", flush=True)
        for t in sorted((t for t in offered if t in wanted), key=lambda t: wanted[t]):
            requests.append({"lang_code": lang, "resource_type": t, "book_code": a.captain_book})
    request: dict[str, docx_real.JsonValue] = {"email_address": None, "assembly_strategy_kind": "blo", "assembly_layout_kind": "1c", "generate_pdf": False, "generate_epub": False, "generate_docx": True,
                                               "resource_requests": requests, "tw_mode": "include"}
    words_link_targets(a, out, record, "+".join(langs), "captain-" + "+".join(langs), request, f"{a.captain_book}: ulb, tn, tw, bc or tq, by chapter, every definition")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--api", default="http://localhost:5005")
    ap.add_argument("--files", default="http://localhost:8089")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--langs", default="en,ceb,es-419")
    ap.add_argument("--book", default="luk")
    ap.add_argument("--captain-langs", default="en,es-419", help="the languages of the one request of several (the captain's hand test: two languages, the Translation Words with every definition, interleaved by chapter); empty: none")
    ap.add_argument("--captain-book", default="mat")
    ap.add_argument("--pdf-langs", default="en", help="the languages whose Translation Words requests are also made as PDFs, by both engines (empty: none)")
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
            if lang in [x for x in a.pdf_langs.split(",") if x]:
                entries: dict[str, int] = {}
                pages: dict[tuple[str, str], int] = {}
                for mode in ("include", "include_used"):
                    stem = f"{lang}-tw-{mode}"
                    docx_real.request_docx(a.api, a.files, body(lang, a.book, ["tw"], tw_mode=mode), ("docx",), out, stem)
                    entries[mode] = docx_check.tw_block_styles(docx_check.Docx.open(out / f"{stem}.docx")).get("Heading2", 0)
                    for engine, prince in (("weasyprint", False), ("prince", True)):
                        pdf_stem = f"{lang}-tw-{mode}-{engine}"
                        request = {**body(lang, a.book, ["tw"], tw_mode=mode), "generate_docx": False, "generate_pdf": True, "use_prince": prince}
                        docx_real.request_docx(a.api, a.files, request, ("pdf",), out, pdf_stem, path="/documents")
                        pages[(mode, engine)] = pdf_pages(out / f"{pdf_stem}.pdf")
                print(f"  entries and pages ({lang}, tw only, {a.book}): Word {entries}, PDF {pages}", flush=True)
                record(lang, f"tw only, {a.book}: include_used against include, Word and both PDF engines", "same words in every format", used_words_in_every_format([], entries, pages))
            record(lang, "tw only, include", "tw_backlinks", docx_check.tw_backlinks(doc, expect_uses=False))
            if "ulb" in offered:
                stem = f"{lang}-ulb+tw-include_used"
                docx_real.request_docx(a.api, a.files, body(lang, a.book, ["ulb", "tw"], tw_mode="include_used"), ("docx",), out, stem)
                doc = docx_check.Docx.open(out / f"{stem}.docx")
                record(lang, "ulb + tw, include_used", "tw_definitions", docx_check.tw_definitions(doc, page_break=True))
                print(f"  styles of the block ({lang}, ulb + tw, include_used): {docx_check.tw_block_styles(doc)}", flush=True)
                record(lang, "ulb + tw, include_used", "tw_backlinks", docx_check.tw_backlinks(doc))
                record(lang, "ulb + tw, include_used", "chapter_field", docx_check.chapter_field(doc))
                record(lang, "ulb + tw, include_used", "tw_link_targets", docx_check.tw_link_targets(doc))
                words_link_targets(a, out, record, lang, f"{lang}-ulb+tw-include", body(lang, a.book, ["ulb", "tw"], tw_mode="include"), "ulb + tw, include")
    langs = [x for x in a.captain_langs.split(",") if x]
    if langs:
        captain_case(a, out, record, langs)
    (out / "summary.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{checked} checks, {failures} failed")
    return 1 if failures or not checked else 0


if __name__ == "__main__":
    raise SystemExit(main())
