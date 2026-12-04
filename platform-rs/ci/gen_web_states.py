"""The states files of the web catalogs' machine drafts (docs/L10N.md, "The web pages").

`crates/doc-l10n/catalog/web/<area>/en.json` is the English source of one area; `catalog/web/<area>/draft/<lang>.json` is a language's draft of it (written by a
machine, never approved) and `<lang>.states.json` beside it records, for every message, the state `draft` and the hash of the English text it was drafted from
(the first 8 hex digits of the SHA-256 of the UTF-8 text: `doc_l10n::source_hash`). The store reads a draft only while that hash equals the hash of the English
text now in the source, so a change to the English makes the draft unreadable until it is redrafted and the states file is written again.

    python ci/gen_web_states.py            check: every draft file has a states file that is exactly what the English gives (exit 1 if not)
    python ci/gen_web_states.py --write    write the states files (after drafting or redrafting)

No third-party packages; mypy --strict clean.
"""

from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

WEB = Path(__file__).resolve().parents[1] / "crates" / "doc-l10n" / "catalog" / "web"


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
    return json.dumps(states, ensure_ascii=False, indent=2) + "\n"


def main(argv: list[str]) -> int:
    write = "--write" in argv
    problems: list[str] = []
    for area_dir in sorted(p for p in WEB.iterdir() if p.is_dir()):
        english = read_flat(area_dir / "en.json")
        for draft_file in sorted((area_dir / "draft").glob("*.json")):
            if draft_file.name.endswith(".states.json"):
                continue
            draft = read_flat(draft_file)
            for stray in sorted(set(draft) - set(english)):
                problems.append(f"{draft_file.relative_to(WEB)}: `{stray}` is not an English id of the area")
            states_file = draft_file.with_name(draft_file.stem + ".states.json")
            want = render(expected_states(english, draft))
            have = states_file.read_text(encoding="utf-8") if states_file.exists() else None
            if have != want:
                if write:
                    states_file.write_text(want, encoding="utf-8")
                    print(f"wrote {states_file.relative_to(WEB)}")
                else:
                    problems.append(f"{states_file.relative_to(WEB)}: missing or not what the English gives (run: python ci/gen_web_states.py --write)")
    for p in problems:
        print(p)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
