"""Write (or with --check, verify) `crates/doc-l10n/catalog/gateways.json`: the set of gateway languages of the localization fallback chain.

The set is DOC's own list, `GATEWAY_LANGUAGES` in `backend/doc/domain/constants.py` (read with `ast`, literals only; nothing of DOC is imported), plus the gateways
of the API snapshot (`catalog/gateway_relations.json`) that the captain named as needed although DOC's list lacks them (`API_ONLY`: `arb`, which the `pt`/`ar`
curation depends on, and `hy`). Each member maps to itself (the table says which languages are gateways; which language depends on which comes from the API snapshot).
The file marks the additions (`_api_only`) and the DOC code the API does not have as a gateway (`_not_in_api`: `aju`).

`--check` fails when the file is not what these inputs give, and also when the API snapshot has a gateway that is neither in DOC's list nor in `API_ONLY`: a new
gateway in a refreshed snapshot is a decision (add it to `API_ONLY` on purpose), not something this script absorbs. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import ast
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RS = ROOT / "platform-rs"
CONSTANTS = ROOT / "backend" / "doc" / "domain" / "constants.py"
REL = RS / "crates" / "doc-l10n" / "catalog" / "gateway_relations.json"
OUT = RS / "crates" / "doc-l10n" / "catalog" / "gateways.json"
API_ONLY = ("arb", "hy")


def doc_gateways(path: Path) -> list[str]:
    tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
    for node in tree.body:
        if isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name) and node.target.id == "GATEWAY_LANGUAGES" and node.value is not None:
            call = node.value
            if isinstance(call, ast.Call) and call.args:
                value: object = ast.literal_eval(call.args[0])
                if isinstance(value, list) and all(isinstance(x, str) for x in value):
                    return [str(x) for x in value]
    raise SystemExit(f"{path}: no GATEWAY_LANGUAGES = frozenset([...])")


def api_gateways(path: Path) -> set[str]:
    body = json.loads(path.read_text(encoding="utf-8"))
    rel = body["relations"]
    if not isinstance(rel, dict):
        raise SystemExit(f"{path}: relations is not an object")
    return {str(g) for gates in rel.values() for g in gates}


def render(doc: list[str], api: set[str]) -> str:
    unknown = sorted(api - set(doc) - set(API_ONLY))
    if unknown:
        raise SystemExit(f"API gateways that are neither DOC's nor in API_ONLY: {unknown}; add them to API_ONLY on purpose or leave them out")
    bad = [g for g in API_ONLY if g in doc or g not in api]
    if bad:
        raise SystemExit(f"API_ONLY entries that are in DOC's list or not API gateways: {bad}")
    members = sorted(set(doc) | set(API_ONLY))
    not_in_api = sorted(set(doc) - api)
    lines = [
        "{",
        f'  "_source": {json.dumps(f"DOC backend/doc/domain/constants.py GATEWAY_LANGUAGES ({len(set(doc))} codes) plus the API-only gateways named in _api_only; written by platform-rs/ci/gen_gateways.py")},',
        '  "_note": "The set of gateway languages. Each maps to itself: which language depends on which gateway is in gateway_relations.json (DOC\'s language API), not here.",',
        f'  "_api_only": {json.dumps(list(API_ONLY))},',
        f'  "_not_in_api": {json.dumps(not_in_api)},',
    ]
    for i, g in enumerate(members):
        lines.append(f"  {json.dumps(g)}: {json.dumps(g)}{',' if i + 1 < len(members) else ''}")
    lines.append("}")
    return "\n".join(lines) + "\n"


def main(argv: list[str]) -> int:
    check = argv == ["--check"]
    if argv and not check:
        raise SystemExit("usage: gen_gateways.py [--check]")
    text = render(doc_gateways(CONSTANTS), api_gateways(REL))
    if check:
        if OUT.read_text(encoding="utf-8") != text:
            print(f"{OUT}: is not what constants.py and the snapshot give", file=sys.stderr)
            return 1
        print(f"{OUT}: up to date")
        return 0
    OUT.write_text(text, encoding="utf-8")
    print(f"wrote {OUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
