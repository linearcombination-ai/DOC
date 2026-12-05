"""Write (or with --check, verify) `crates/doc-l10n/catalog/gateways.json`: the set of gateway languages of the localization fallback chain.

The set is DOC's own list, `GATEWAY_LANGUAGES` in `backend/doc/domain/constants.py` (read with `ast`, literals only; nothing of DOC is imported), plus the gateways
of the API snapshot (`catalog/gateway_relations.json`) that the captain named as needed although DOC's list lacks them (`API_ONLY`: `arb`, which the `pt`/`ar`
curation depends on, and `hy`). Each member maps to itself (the table says which languages are gateways; which language depends on which comes from the API snapshot).
The file marks the additions (`_api_only`) and the DOC code the API does not have as a gateway (`_not_in_api`: `aju`).

`--check` fails when the file is not what these inputs give, and also when the API snapshot has a gateway that is neither in DOC's list nor in `API_ONLY`: a new
gateway in a refreshed snapshot is a decision (add it to `API_ONLY` on purpose), not something this script absorbs.

**What `--check` means since the gateway-language round.** The set of the gateway-language resolver (`doc_l10n::resolve_gateway`) is no longer this file: it is the API's own flag,
a dated snapshot (`catalog/gateway_flags.json`, written by `ci/refresh_gateway_flags.py`, 37 languages on 2026-12-05). This file stays what it was, **DOC's table**: the explicit
step of the label chain under `required` (rule C) and the languages DOC's language page calls gateways, so nothing that `required` documents read moves. What `--check` adds is
the tie between the two: every flagged language must be in this table, in `API_ONLY`, or in `FLAG_ONLY` (flagged languages that nobody names as a gateway and that DOC's table
does not carry: `ur-deva`, 0 dependents), and every `API_ONLY` entry must still be an API gateway. A refreshed flag snapshot that flags a language outside all three is a decision
(a reviewer adds it to `FLAG_ONLY` or `API_ONLY` on purpose), not something absorbed. It does **not** require that the table's members are flagged (62 are not: `pt`, `ar`, `es`, ...).
mypy --strict clean, no typing.Any.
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
FLAGS = RS / "crates" / "doc-l10n" / "catalog" / "gateway_flags.json"
API_ONLY = ("arb", "hy")
# flagged by the API, in neither DOC's list nor `API_ONLY`, and carried by no one as a gateway (no relation names it): not added to this table, kept for the resolver's set only
FLAG_ONLY = ("ur-deva",)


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


def flagged(path: Path) -> set[str]:
    body = json.loads(path.read_text(encoding="utf-8"))
    flags = body["flags"]
    if not isinstance(flags, dict) or len(flags) != body["_flagged"]:
        raise SystemExit(f"{path}: flags is not an object of _flagged entries")
    return {str(k) for k in flags}


def check_flags(doc: list[str], api: set[str], flags: set[str]) -> None:
    """The tie between this table and the API flag (module doc): every flagged language is DOC's, `API_ONLY` or `FLAG_ONLY`; `FLAG_ONLY` is nobody's gateway and not DOC's."""
    unknown = sorted(flags - set(doc) - set(API_ONLY) - set(FLAG_ONLY))
    if unknown:
        raise SystemExit(f"flagged gateways that are in neither DOC's list, API_ONLY nor FLAG_ONLY: {unknown}; add them on purpose or leave them out of the snapshot")
    bad = [g for g in FLAG_ONLY if g in doc or g in API_ONLY or g in api or g not in flags]
    if bad:
        raise SystemExit(f"FLAG_ONLY entries that are DOC's, API_ONLY, someone's gateway in the relations, or no longer flagged: {bad}")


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
    doc = doc_gateways(CONSTANTS)
    api = api_gateways(REL)
    text = render(doc, api)
    check_flags(doc, api, flagged(FLAGS))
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
