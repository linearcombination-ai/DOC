"""Write (or with --check, verify) the DRAFT curation file `crates/doc-l10n/catalog/gateway_curation.json`: for every set of gateways that some language has together
(`ar+arb`, `pt+pt-br`, ...), the order in which the label chain tries them.

Rule C of the localization plan (captain, 2026-12-04): an explicit curation list for the several-gateway languages. The list is seeded here, by machine, as an
**UNREVIEWED DRAFT**: each combination is ordered by the gateway's content count (the API's `language.contents_aggregate.count`, largest first, ties by code).
The file says so in `_status`, and has `_reviewed_by` / `_reviewed_on` for the reviewer (the curators are meant to be the language approvers; still to be decided).

Inputs: the relation snapshot (`catalog/gateway_relations.json`) and saved GraphQL responses of the content counts (`--pages FILE...`, one per page; **CI never calls the
live API**). The query that gives the counts is recorded in the file (`_content_query`). `--date` is the day the counts were read (never taken from the clock).

Refusing to overwrite a reviewed file: once `_status` is not `UNREVIEWED DRAFT` (a reviewer has edited it), a run that writes stops unless `--force` is given. `--check`
writes nothing and fails when `--out` is not what these inputs give. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CATALOG = ROOT / "crates" / "doc-l10n" / "catalog"
DEFAULT_REL = CATALOG / "gateway_relations.json"
DEFAULT_OUT = CATALOG / "gateway_curation.json"
DRAFT = "UNREVIEWED DRAFT"
CONTENT_QUERY = "query{language(where:{ietf_code:{_in:[<the gateways of the snapshot>]}}){ietf_code contents_aggregate{aggregate{count}}}}"


def as_dict(value: object, what: str) -> dict[str, object]:
    if not isinstance(value, dict):
        raise SystemExit(f"{what}: not an object")
    return {str(k): v for k, v in value.items()}


def as_list(value: object, what: str) -> list[object]:
    if not isinstance(value, list):
        raise SystemExit(f"{what}: not a list")
    return list(value)


def combinations(relations: dict[str, object]) -> dict[str, list[str]]:
    """`'ar+arb' -> ['ar', 'arb']` for every set of 2 or more gateways that a language has (lower case, ascending)."""
    out: dict[str, list[str]] = {}
    for dep, raw in relations.items():
        gates = [str(g).lower() for g in as_list(raw, dep)]
        if len(gates) > 1:
            out["+".join(sorted(gates))] = sorted(gates)
    return dict(sorted(out.items()))


def contents(pages: list[Path]) -> dict[str, int]:
    out: dict[str, int] = {}
    for path in pages:
        body = as_dict(json.loads(path.read_text(encoding="utf-8")), str(path))
        if "errors" in body:
            raise SystemExit(f"{path}: the API answered with errors")
        for raw in as_list(as_dict(body.get("data"), str(path)).get("language"), f"{path}: data.language"):
            row = as_dict(raw, "language row")
            code = row.get("ietf_code")
            agg = as_dict(as_dict(row.get("contents_aggregate"), "contents_aggregate").get("aggregate"), "aggregate").get("count")
            if not isinstance(code, str) or not isinstance(agg, int) or isinstance(agg, bool):
                raise SystemExit(f"{path}: a language row without a code or a count")
            if code.lower() in out:
                raise SystemExit(f"{path}: {code!r} counted twice")
            out[code.lower()] = agg
    return out


def render(rel_body: dict[str, object], counts: dict[str, int], date: str) -> str:
    combos = combinations(as_dict(rel_body.get("relations"), "relations"))
    used = sorted({g for gates in combos.values() for g in gates})
    missing = [g for g in used if g not in counts]
    if missing:
        raise SystemExit(f"no content count for {missing}")
    head = [
        ("_status", DRAFT),
        ("_reviewed_by", None),
        ("_reviewed_on", None),
        (
            "_note",
            "Rule C (captain, 2026-12-04): which gateway a language with several gateways uses, tried in this order, first approved label set wins. Seeded by machine, "
            "NOT reviewed by anyone who knows the languages: a reviewer (the language approvers; still to be decided) edits `combinations`, writes their name and the date "
            "in `_reviewed_by` / `_reviewed_on`, and changes `_status`. `content` only records the numbers the draft order came from.",
        ),
        ("_basis", "draft order: largest content count first (ties by code), from the gateway's `contents_aggregate.count` in DOC's language API"),
        ("_content_query", CONTENT_QUERY),
        ("_content_date", date),
        ("_relations_date", rel_body.get("_date")),
    ]
    lines = ["{"]
    for key, value in head:
        lines.append(f"  {json.dumps(key)}: {json.dumps(value, ensure_ascii=False)},")
    lines.append('  "combinations": {')
    items = list(combos.items())
    for i, (key, gates) in enumerate(items):
        order = sorted(gates, key=lambda g: (-counts[g], g))
        lines.append(f"    {json.dumps(key)}: {json.dumps(order)}{',' if i + 1 < len(items) else ''}")
    lines.append("  },")
    lines.append('  "content": {')
    for i, g in enumerate(used):
        lines.append(f"    {json.dumps(g)}: {counts[g]}{',' if i + 1 < len(used) else ''}")
    lines.append("  }")
    lines.append("}")
    return "\n".join(lines) + "\n"


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").split("\n\n")[0])
    ap.add_argument("--pages", nargs="+", type=Path, required=True, help="saved GraphQL responses with the content counts")
    ap.add_argument("--date", required=True, help="YYYY-MM-DD, the day the counts were read")
    ap.add_argument("--relations", type=Path, default=DEFAULT_REL)
    ap.add_argument("--out", type=Path, default=DEFAULT_OUT)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--force", action="store_true", help="overwrite a file that is no longer an unreviewed draft")
    args = ap.parse_args(argv)
    if len(args.date) != 10 or args.date[4] != "-" or args.date[7] != "-" or not (args.date[:4] + args.date[5:7] + args.date[8:]).isdigit():
        raise SystemExit("--date must be YYYY-MM-DD")
    text = render(as_dict(json.loads(args.relations.read_text(encoding="utf-8")), str(args.relations)), contents(args.pages), args.date)
    have = args.out.read_text(encoding="utf-8") if args.out.exists() else ""
    if args.check:
        if have != text:
            print(f"{args.out}: is not what these inputs give", file=sys.stderr)
            return 1
        print(f"{args.out}: up to date")
        return 0
    if have and not args.force and json.loads(have).get("_status") != DRAFT:
        print(f"{args.out}: has been reviewed (status {json.loads(have).get('_status')!r}); not overwritten without --force", file=sys.stderr)
        return 2
    args.out.write_text(text, encoding="utf-8")
    print(f"wrote {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
