"""The states files of the label drafts (docs/L10N.md, "Labels in other languages"): `catalog/draft/<lang>.states.json` for each `catalog/draft/<lang>.json`.

`crates/doc-l10n/catalog/en.json` is the English source; `catalog/draft/<lang>.json` is a language's draft of the document labels (written by a machine, never approved)
and `<lang>.states.json` beside it records, for every message, the state `draft` and the hash of the English text it was drafted from (the first 8 hex digits of the
SHA-256 of the UTF-8 text: `doc_l10n::source_hash`). The store reads a draft only while that hash equals the hash of the English text now in the source, so a change to the
English makes the draft unreadable until it is redrafted and the states file is written again. Same job as `gen_web_states.py`, for the document labels.

A draft file with **no** states file is *inert* and stays so when it sits beside an approved catalog (`catalog/<lang>.json`): those are the bridge-note wordings of the twelve
STET languages, which nothing reads. A draft file with no states file and no approved catalog is a language that still needs its states file: `--write` writes it, the check
fails until it exists (and `crates/doc-l10n/build.rs` refuses to build until it exists).

    python ci/gen_label_states.py            check: every draft file that is not inert has the states file the English gives (exit 1 if not)
    python ci/gen_label_states.py --write    write those states files (after drafting or redrafting)

No third-party packages; mypy --strict clean.
"""

from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

CATALOG = Path(__file__).resolve().parents[1] / "crates" / "doc-l10n" / "catalog"


def source_hash(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()[:8]


def read_flat(path: Path) -> dict[str, str]:
    data = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(data, dict):
        raise SystemExit(f"{path}: not a JSON object")
    out: dict[str, str] = {}
    for key, value in data.items():
        if not isinstance(key, str) or not isinstance(value, str):
            raise SystemExit(f"{path}: `{key}` is not a string")
        out[key] = value
    return out


def expected_states(english: dict[str, str], draft: dict[str, str]) -> dict[str, dict[str, str]]:
    return {i: {"en": source_hash(english[i]), "state": "draft"} for i in sorted(draft) if i in english}


def render(states: dict[str, dict[str, str]]) -> str:
    """The exact bytes of a states file: keys sorted, two-space indent, no ASCII escapes, a final newline."""
    return json.dumps(states, ensure_ascii=False, indent=2, sort_keys=True) + "\n"


def is_inert(draft_file: Path, catalog: Path = CATALOG) -> bool:
    """A draft with no states file beside an approved catalog of the language: the STET bridge-note wording, read by nothing."""
    states = draft_file.with_name(draft_file.stem + ".states.json")
    return not states.exists() and (catalog / f"{draft_file.stem}.json").exists()


def main(argv: list[str]) -> int:
    write = "--write" in argv
    if [a for a in argv if a != "--write"]:
        raise SystemExit("usage: gen_label_states.py [--write]")
    english = read_flat(CATALOG / "en.json")
    problems: list[str] = []
    for draft_file in sorted((CATALOG / "draft").glob("*.json")):
        if draft_file.name.endswith(".states.json") or is_inert(draft_file):
            continue
        draft = read_flat(draft_file)
        for stray in sorted(set(draft) - set(english)):
            problems.append(f"draft/{draft_file.name}: `{stray}` is not an English id")
        states_file = draft_file.with_name(draft_file.stem + ".states.json")
        want = render(expected_states(english, draft))
        have = states_file.read_text(encoding="utf-8") if states_file.exists() else None
        if have != want:
            if write:
                states_file.write_text(want, encoding="utf-8")
                print(f"wrote draft/{states_file.name}")
            else:
                problems.append(f"draft/{states_file.name}: missing or not what the English gives (run: python ci/gen_label_states.py --write)")
    for p in problems:
        print(p)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
