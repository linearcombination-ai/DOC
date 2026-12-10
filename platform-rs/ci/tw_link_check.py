"""The link-class check (`docx_check.tw_link_targets`, `tw_link_targets_html`, `tw_entries_in_docx`) on the languages a survey picked, against a running stack.

    python ci/tw_link_check.py --api http://localhost:5005 --files http://localhost:8089 --out DIR --langs es-419,pt-br,fr [--book luk]

The always-on docx job runs the check on en, ceb and es-419 only; `ci/tw_survey.py` reads the Translation Words file names and titles of every language and says which ones are odd (`selected-languages.txt`:
the odd ones, and the big ones that were reached). For each language this makes one Word file with the Bible and every Translation Words definition (`ulb` or `ult` + `tw`, `tw_mode` include; the words
alone when the language has no Bible for the book), and the HTML of the same request, and runs `docx_looks.words_link_targets` on them: every list link goes to its own word's entry in the Word file and in
the HTML, every entry of the HTML is in the Word file. A language whose request fails, or that does not offer Translation Words for the book, is a FAIL (said so, never skipped silently). Exit 1 on a FAIL or
when nothing was checked. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import sys
import urllib.error
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import docx_looks  # noqa: E402
import docx_real  # noqa: E402

BIBLES = ("ulb", "ult")


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").split("\n")[0])
    ap.add_argument("--api", default="http://localhost:5005")
    ap.add_argument("--files", default="http://localhost:8089")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--langs", required=True, help="a comma list, or @FILE with one (the survey's selected-languages.txt)")
    ap.add_argument("--book", default="luk")
    a = ap.parse_args(argv)
    out: Path = a.out
    out.mkdir(parents=True, exist_ok=True)
    langs = [x for x in (Path(a.langs[1:]).read_text(encoding="utf-8") if a.langs.startswith("@") else a.langs).strip().split(",") if x]
    lines = ["| language | request | check | result |", "|---|---|---|---|"]
    failures = checked = 0

    def record(lang: str, what: str, check: str, problems: list[str]) -> None:
        nonlocal failures, checked
        checked += 1
        failures += bool(problems)
        lines.append(f"| {lang} | {what} | {check} | {'PASS' if not problems else 'FAIL: ' + '; '.join(problems)[:300]} |")
        print(lines[-1], flush=True)

    for lang in langs:
        try:
            offered = docx_real.resource_types(a.api, lang, a.book)
            if "tw" not in offered:
                record(lang, f"{a.book}", "Translation Words offered", [f"the language offers {offered} for {a.book}: no Translation Words, nothing to check"])
                continue
            bible = next((t for t in BIBLES if t in offered), None)
            types = [bible, "tw"] if bible else ["tw"]
            request = docx_looks.body(lang, a.book, types, tw_mode="include")
            docx_looks.words_link_targets(a, out, record, lang, f"{lang}-{'+'.join(types)}-include", request, f"{'+'.join(types)}, include")
        except (SystemExit, OSError, urllib.error.URLError, ValueError) as e:
            record(lang, a.book, "the request", [f"{type(e).__name__}: {e}"])
    (out / "summary.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{checked} checks, {failures} failed")
    return 1 if failures or not checked else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
