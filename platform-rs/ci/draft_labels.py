"""Write the label drafts of one language: `catalog/draft/<lang>.json` and `<lang>.states.json` from a file of translations.

This is the helper the first round's `gen_drafts.py` was (it lived in the task's data directory and carried the six languages' translations inside the script); here the
translations are an input file, so the helper is the same for every language and the batches of languages add files only (docs/L10N.md, "Adding a language").

    python ci/draft_labels.py --lang fr --from fr_translations.json            check the file and show what would be written
    python ci/draft_labels.py --lang fr --from fr_translations.json --write    write catalog/draft/fr.json and fr.states.json

`--from` is a flat JSON object `{"id": "translated ICU message", ...}`. The ids must be **exactly** the label group (below) that the English catalog has, except that a draft
that already exists keeps the messages the input does not repeat (a language with approved STET labels keeps them out of the draft; the bridge note drafted before stays).
Checks, each a reason to write nothing: every id of the group is there and none is extra; every message uses exactly the English message's placeholders (names found in
`{name}` and `{name, plural, ...}`); no message is empty; a message that differs from the English only by being the English is counted (more than four untranslated is refused:
the separator and script-only names are the usual few).

The group (what `crates/doc-l10n/tests/draft.rs` asks of every draft): every English id starting with `doc_` or `passages_`, plus `common_list_separator`, `common_bridge_note`,
`common_stet_no_verse_text`, `common_no_passage_text`, `common_tw_link_out` and the five `common_source_note_*` sentences of the notes about a chapter whose source text has a problem, less the seven `doc_resource_name_*` ids of `NEVER_DRAFTED` below: 33 messages. (A language whose STET labels are approved keeps them in `catalog/<lang>.json`; the draft never repeats them, and the group above holds no
`stet_` id.)

The states file is written by `gen_label_states.py`'s rule (state `draft`, the hash of the English text); run `python ci/gen_label_states.py` afterwards to see it agree.
Output bytes are the repository's: keys sorted, two-space indent, no ASCII escapes, a final newline (feeding an existing draft back in writes the same bytes).
Drafting itself (the translation) is the work of the person or agent that fills the input file; native review is separate and nothing here marks a message approved.

No third-party packages; mypy --strict clean.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

from gen_label_states import CATALOG, expected_states, read_flat, render

GROUP_PREFIXES = ("doc_", "passages_")
GROUP_IDS = (
    "common_list_separator",
    "common_bridge_note",
    "common_stet_no_verse_text",
    "common_no_passage_text",
    "common_verse_missing_note",
    "common_tw_link_out",
    "common_source_note_general",
    "common_source_note_run_together",
    "common_source_note_no_verse_numbers",
    "common_source_note_verses_irregular",
    "common_source_note_unclosed_note",
)
# The seven Bible version names with a native title and/or English descriptive words are never machine-drafted (captain's decision; docs/L10N.md "What is machine-drafted"): they
# stay as DOC gives them (the English catalog's text) in every language, so no draft has them and the check refuses one that does.
NEVER_DRAFTED = tuple(f"doc_resource_name_{c}" for c in ("ayt", "tbi", "nav", "blv", "bpb", "f10", "cuv"))
PLACEHOLDER = re.compile(r"\{\s*([A-Za-z_][A-Za-z0-9_]*)\s*[,}]")
MAX_UNTRANSLATED = 4
# Characters that draw nothing. A draft written in the Arabic script may carry the isolates U+2068/U+2069 and, in Persian (`fa`) only, the half-space U+200C; no other invisible
# character (a no-break space draws a space and is not in the set). The same rule as `crates/doc-l10n/tests/web.rs::an_arabic_script_draft_has_no_invisible_character_...`.
INVISIBLE = re.compile("[\u00ad\u061c\u180e\u200b-\u200f\u2028-\u202e\u2060-\u2064\u2066-\u206f\ufeff]")
ISOLATES = "\u2068\u2069"


def invisible_allowed(lang: str) -> str:
    return ISOLATES + ("\u200c" if lang.split("-")[0] == "fa" else "")


def is_arabic_script(text: str) -> bool:
    return any("\u0600" <= c <= "\u06ff" for c in text)


def group_ids(english: dict[str, str]) -> set[str]:
    return {i for i in english if (i.startswith(GROUP_PREFIXES) or i in GROUP_IDS) and i not in NEVER_DRAFTED}


def placeholders(message: str) -> set[str]:
    return set(PLACEHOLDER.findall(message))


def check(lang: str, translations: dict[str, str], english: dict[str, str], existing: dict[str, str]) -> list[str]:
    problems: list[str] = []
    want = group_ids(english)
    merged = dict(existing)
    merged.update(translations)
    for missing in sorted(want - set(merged)):
        problems.append(f"{lang}: `{missing}` is missing")
    for extra in sorted(set(merged) - want):
        problems.append(f"{lang}: `{extra}` is not an id of the label group")
    for i, text in sorted(merged.items()):
        if i not in english:
            continue
        if text.strip() == "":
            problems.append(f"{lang}: `{i}` is empty")
        if placeholders(text) != placeholders(english[i]):
            problems.append(f"{lang}: `{i}` uses {sorted(placeholders(text))}, the English uses {sorted(placeholders(english[i]))}")
    if any(is_arabic_script(t) for t in merged.values()):
        for i, text in sorted(merged.items()):
            for c in sorted(set(INVISIBLE.findall(text))):
                if c not in invisible_allowed(lang):
                    problems.append(f"{lang}: `{i}` has the invisible character U+{ord(c):04X} (an Arabic-script draft may have the isolates, and Persian also U+200C)")
    same = sorted(i for i, text in merged.items() if i in english and text == english[i])
    if len(same) > MAX_UNTRANSLATED:
        problems.append(f"{lang}: {len(same)} messages are the English text ({same}); at most {MAX_UNTRANSLATED} may be")
    return problems


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0] if __doc__ else "")
    parser.add_argument("--lang", required=True, help="language code, as the file is named (fr, es-419, pt-br)")
    parser.add_argument("--from", dest="source", required=True, type=Path, help="flat JSON object of translated messages")
    parser.add_argument("--write", action="store_true", help="write the files (without it: check only)")
    parser.add_argument("--catalog", type=Path, default=CATALOG, help="catalog directory (default: crates/doc-l10n/catalog)")
    args = parser.parse_args(argv)
    english = read_flat(args.catalog / "en.json")
    translations = read_flat(args.source)
    target = args.catalog / "draft" / f"{args.lang}.json"
    existing = read_flat(target) if target.exists() else {}
    problems = check(args.lang, translations, english, existing)
    for p in problems:
        print(p)
    if problems:
        return 1
    merged = {**existing, **translations}
    body = json.dumps({k: merged[k] for k in sorted(merged)}, ensure_ascii=False, indent=2, sort_keys=True) + "\n"
    states = render(expected_states(english, merged))
    if not args.write:
        print(f"{args.lang}: {len(merged)} messages, no problem found (add --write to write {target.name} and {args.lang}.states.json)")
        return 0
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(body, encoding="utf-8")
    target.with_name(f"{args.lang}.states.json").write_text(states, encoding="utf-8")
    print(f"wrote draft/{args.lang}.json and draft/{args.lang}.states.json ({len(merged)} messages)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
