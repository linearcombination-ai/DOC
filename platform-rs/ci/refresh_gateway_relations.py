"""Write (or with --check, verify) `crates/doc-l10n/catalog/gateway_relations.json`: which gateway language(s) each language depends on, as DOC's language API has it.

Source: the Hasura service DOC uses, `https://api.bibleineverylanguage.org/v1/graphql`, table `gateway_language_to_dependent_language` (read only, no login).
The snapshot records the source, the query, the date, and the row count; the data is a map `dependent code -> [gateway codes]`.

Two ways to give it the rows, both producing the same bytes for the same rows:

* `--pages FILE...`: saved GraphQL responses (`{"data": {"gateway_language_to_dependent_language": [...]}}`), one file per page. This is what CI and the
  tests use: **CI never calls the live API.**
* `--live`: fetch the pages from the API, `limit` 3000 per request, a pause between requests (a handful of requests in all).

`--date YYYY-MM-DD` (the day the rows were read) is required; the date is never taken from the clock, so a run is reproducible. `--out FILE` is where to write
(default: the catalog file). `--check` writes nothing and fails when the file is not what these rows give (for a test: pages in, expected file given as `--out`).

Determinism: dependents are written in plain code order (byte order of the code as the API spells it); the gateways of a dependent are written in plain code
order too. That order is a **placeholder**, not a ranking, and it does not depend on the collation of the server's database. A row whose `*_ietf` column
disagrees with the joined language, a repeated pair, or a language that is its own gateway stops the run: the data is not written half-checked.

mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_OUT = ROOT / "crates" / "doc-l10n" / "catalog" / "gateway_relations.json"
URL = "https://api.bibleineverylanguage.org/v1/graphql"
TABLE = "gateway_language_to_dependent_language"
PAGE = 3000
QUERY = (
    "query($l:Int!,$o:Int!){ gateway_language_to_dependent_language("
    "order_by:[{gateway_language_ietf:asc},{dependent_language_ietf:asc}],limit:$l,offset:$o){"
    "gateway_language_ietf dependent_language_ietf "
    "gateway_language{ietf_code english_name iso6393} dependent_language{ietf_code english_name iso6393} } }"
)
ORDER_NOTE = (
    "placeholder, not a ranking: the gateways of a language are listed in ascending code order (byte order of the code); no rule for choosing among them is decided"
)


def as_dict(value: object, what: str) -> dict[str, object]:
    if not isinstance(value, dict):
        raise SystemExit(f"{what}: not an object")
    return {str(k): v for k, v in value.items()}


def as_list(value: object, what: str) -> list[object]:
    if not isinstance(value, list):
        raise SystemExit(f"{what}: not a list")
    return list(value)


def as_str(value: object, what: str) -> str:
    if not isinstance(value, str) or value == "":
        raise SystemExit(f"{what}: not a non-empty string")
    return value


def page_rows(body: object, what: str) -> list[object]:
    """The rows of one GraphQL response body; an `errors` entry or a missing table is a stop."""
    top = as_dict(body, what)
    if "errors" in top:
        raise SystemExit(f"{what}: the API answered with errors: {top['errors']}")
    data = as_dict(top.get("data"), f"{what}: data")
    return as_list(data.get(TABLE), f"{what}: data.{TABLE}")


def relations(rows: list[object]) -> tuple[dict[str, list[str]], int]:
    """`dependent -> sorted gateways`, and the number of rows. Stops on a row that fails the checks in the module doc."""
    seen: set[tuple[str, str]] = set()
    out: dict[str, set[str]] = {}
    for i, raw in enumerate(rows):
        row = as_dict(raw, f"row {i}")
        gate = as_str(row.get("gateway_language_ietf"), f"row {i}: gateway_language_ietf")
        dep = as_str(row.get("dependent_language_ietf"), f"row {i}: dependent_language_ietf")
        for column, code, key in (("gateway_language", gate, "gateway"), ("dependent_language", dep, "dependent")):
            joined = as_dict(row.get(column), f"row {i}: {column}")
            if joined.get("ietf_code") != code:
                raise SystemExit(f"row {i}: the {key} column {code!r} differs from the joined language {joined.get('ietf_code')!r}")
        if gate == dep:
            raise SystemExit(f"row {i}: {gate!r} is its own gateway")
        if (gate, dep) in seen:
            raise SystemExit(f"row {i}: the pair {gate!r} -> {dep!r} is repeated")
        seen.add((gate, dep))
        out.setdefault(dep, set()).add(gate)
    return {dep: sorted(gates) for dep, gates in sorted(out.items())}, len(rows)


def render(rel: dict[str, list[str]], row_count: int, date: str) -> str:
    """The file's text: header fields first, then one line per dependent; always the same bytes for the same input."""
    gateways = {g for gates in rel.values() for g in gates}
    head = [
        ("_source", f"{URL} (table {TABLE}; read only, no login)"),
        ("_query", QUERY),
        ("_date", date),
        ("_order", ORDER_NOTE),
    ]
    lines = ["{"]
    for key, value in head:
        lines.append(f"  {json.dumps(key)}: {json.dumps(value, ensure_ascii=False)},")
    lines.append(f'  "_rows": {row_count},')
    lines.append(f'  "_dependents": {len(rel)},')
    lines.append(f'  "_gateways": {len(gateways)},')
    lines.append('  "relations": {')
    items = list(rel.items())
    for i, (dep, gates) in enumerate(items):
        comma = "," if i + 1 < len(items) else ""
        lines.append(f"    {json.dumps(dep, ensure_ascii=False)}: {json.dumps(gates, ensure_ascii=False)}{comma}")
    lines.append("  }")
    lines.append("}")
    return "\n".join(lines) + "\n"


def fetch_live() -> list[object]:
    """All rows from the live API (curl: the API's front door refuses Python's default client)."""
    rows: list[object] = []
    offset = 0
    while True:
        body = json.dumps({"query": QUERY, "variables": {"l": PAGE, "o": offset}})
        done = subprocess.run(
            ["curl", "-sS", "--fail", "-m", "180", "-H", "content-type: application/json", "--data", body, URL],
            capture_output=True,
            text=True,
            check=False,
        )
        if done.returncode != 0:
            raise SystemExit(f"curl failed ({done.returncode}): {done.stderr.strip()}")
        got = page_rows(json.loads(done.stdout), f"live page at offset {offset}")
        rows.extend(got)
        if len(got) < PAGE:
            return rows
        offset += PAGE
        time.sleep(1)


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0] if __doc__ else "")
    src = ap.add_mutually_exclusive_group(required=True)
    src.add_argument("--pages", nargs="+", type=Path, help="saved GraphQL responses, one file per page (what CI uses)")
    src.add_argument("--live", action="store_true", help="fetch from the live API (never in CI)")
    ap.add_argument("--date", required=True, help="YYYY-MM-DD, the day the rows were read (never taken from the clock)")
    ap.add_argument("--out", type=Path, default=DEFAULT_OUT)
    ap.add_argument("--check", action="store_true", help="write nothing; fail if --out is not what these rows give")
    args = ap.parse_args(argv)
    if len(args.date) != 10 or args.date[4] != "-" or args.date[7] != "-" or not (args.date[:4] + args.date[5:7] + args.date[8:]).isdigit():
        raise SystemExit("--date must be YYYY-MM-DD")
    rows: list[object] = []
    if args.live:
        rows = fetch_live()
    else:
        for path in args.pages:
            rows.extend(page_rows(json.loads(path.read_text(encoding="utf-8")), str(path)))
    rel, count = relations(rows)
    text = render(rel, count, args.date)
    if args.check:
        have = args.out.read_text(encoding="utf-8") if args.out.exists() else ""
        if have != text:
            print(f"{args.out}: is not what these {count} rows give", file=sys.stderr)
            return 1
        print(f"{args.out}: up to date ({count} rows, {len(rel)} dependents)")
        return 0
    args.out.write_text(text, encoding="utf-8")
    print(f"wrote {args.out}: {count} rows, {len(rel)} dependents")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
