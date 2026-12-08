"""One docx per single resource type, for a non-English language and one book, against a running stack: the running header's left text must be the book as
the language writes it (the name `/book_codes_for_lang/<lang>` gives, the wizard's list), whichever type is requested alone (ulb, tn, tn-condensed, tq, bc, tw).

    python ci/docx_single.py --api http://localhost:5005 --files http://localhost:8089 --out DIR [--langs ceb,fr,pt-br,id] [--book luk]

For each language and each type the catalogue offers for the book: request the docx with that one resource, read the left text of the body headers
(`docx_check.header_books`), compare with the list's name, and print the result; the removed finding `name_from_kitchen` must not be in the findings file. A type the language does
not offer is listed as not offered, not as a failure. The title page (its Title paragraph "<language> (<name>): <type> for <book>") must end with the same name. Exit 1 when any
header or title page shows another name than the list's, or when no type was checked at all.

A language kitchen holds no name table for (`--kitchen-gap`, default `id`) cannot show its own name in a document with no scripture of the language: the header and the title show the
English name, and the document must say so: its findings file must carry the warning `name_fell_back_to_english` for that language and book, once (captain, 2026-12-08). That case is
asserted here, not reported as a gap: no finding, a second one, or another name than the English one is a failure; a language with a name must not carry the finding.
mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import docx_check  # noqa: E402
import docx_real  # noqa: E402

ALL_TYPES = ("ulb", "tn", "tn-condensed", "tq", "bc", "tw")


def raised_name_from_kitchen(files: str, key: str) -> bool:
    """Whether the document's findings file still carries the removed finding `name_from_kitchen` (captain, 2026-12-08: no finding says where a header name came from)."""
    try:
        raw = json.loads(docx_real.http(f"{files}/{key}.findings.json", timeout=60))
    except (OSError, ValueError):
        return False  # no findings file: nothing raised
    items = raw if isinstance(raw, list) else raw.get("findings", []) if isinstance(raw, dict) else []
    return any(isinstance(f, dict) and f.get("code") == "name_from_kitchen" for f in items)


def name_fallback_findings(files: str, key: str) -> list[dict[str, object]]:
    """The `name_fell_back_to_english` records of the document's findings file."""
    try:
        raw = json.loads(docx_real.http(f"{files}/{key}.findings.json", timeout=60))
    except (OSError, ValueError):
        return []
    items = raw if isinstance(raw, list) else raw.get("findings", []) if isinstance(raw, dict) else []
    return [f for f in items if isinstance(f, dict) and f.get("code") == "name_fell_back_to_english"]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--api", default="http://localhost:5005")
    ap.add_argument("--files", default="http://localhost:8089")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--langs", default="ceb,fr,pt-br,id")
    ap.add_argument("--book", default="luk")
    ap.add_argument("--kitchen-gap", default="id", help="languages kitchen holds no name table for: a document with no scripture of the language shows the English name and must carry the finding name_fell_back_to_english (asserted)")
    a = ap.parse_args()
    out: Path = a.out
    out.mkdir(parents=True, exist_ok=True)
    lines: list[str] = ["| language | type | list name | header shows | title page says | result |", "|---|---|---|---|---|---|"]
    failures = 0
    checked = 0
    fallbacks = 0
    gap_langs = set(a.kitchen_gap.split(",")) if a.kitchen_gap else set()
    english = {"luk": "Luke"}.get(a.book, "")
    for lang in a.langs.split(","):
        listed = docx_real.book_name_in_list(a.api, lang, a.book)
        offered = docx_real.resource_types(a.api, lang, a.book)
        for rt in ALL_TYPES:
            if rt not in offered:
                lines.append(f"| {lang} | {rt} | {listed} | not offered for {a.book} | | skipped |")
                continue
            body: dict[str, docx_real.JsonValue] = {
                "email_address": None, "assembly_strategy_kind": "lbo", "assembly_layout_kind": "1c", "generate_pdf": False,
                "generate_epub": False, "generate_docx": True, "resource_requests": [{"lang_code": lang, "resource_type": rt, "book_code": a.book}],
            }
            stem = f"{lang}-{rt}"
            key = docx_real.request_docx(a.api, a.files, body, ("docx",), out, stem)
            doc = docx_check.Docx.open(out / f"{stem}.docx")
            shown = docx_check.header_books(doc)
            problems = docx_check.header_books_problems(doc, {listed} if listed else set())
            titles = docx_check.title_strings(doc)
            if raised_name_from_kitchen(a.files, key):
                problems.append("the removed finding name_from_kitchen is raised again")
            title_ok = bool(titles) and titles[0].endswith(f" for {listed}")
            if not title_ok:
                problems.append(f"title page says {titles!r}, not '... for {listed}'")
            ok = not problems and shown == [listed]
            checked += 1
            found = name_fallback_findings(a.files, key)
            if not ok and rt != "ulb" and lang in gap_langs and shown == [english] and titles and titles[0].endswith(f" for {english}"):
                # no name table and no scripture of the language in the request: the English name is what the language gets, and the document says so, once
                fb_problems = [] if len(found) == 1 and found[0].get("lang") == lang and found[0].get("book") == a.book and found[0].get("severity") == "warning" else [f"expected one warning name_fell_back_to_english for {lang}/{a.book}, the findings file has {found!r}"]
                fallbacks += 1
                failures += 1 if fb_problems else 0
                lines.append(f"| {lang} | {rt} | {listed} | {shown} | {titles[0] if titles else ''} | {'PASS: English name, finding name_fell_back_to_english raised once' if not fb_problems else 'FAIL ' + '; '.join(fb_problems)} |")
                continue
            if found:
                problems.append(f"the document shows the language's name but raises name_fell_back_to_english {found!r}")
                ok = False
            failures += 0 if ok else 1
            lines.append(f"| {lang} | {rt} | {listed} | {shown} | {titles[0] if titles else ''} | {'PASS' if ok else 'FAIL ' + '; '.join(problems)} |")
    lines.append("")
    lines.append(f"{checked} single-type documents checked, {failures} failed, {fallbacks} with the English name and the finding name_fell_back_to_english (kitchen has no table)")
    text = "\n".join(lines)
    print(text, flush=True)
    (out / "single-summary.md").write_text(text + "\n", encoding="utf-8")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as f:
            f.write("### Running header, one resource type at a time\n\n" + text + "\n")
    return 1 if failures or checked == 0 else 0


if __name__ == "__main__":
    raise SystemExit(main())
