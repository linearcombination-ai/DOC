"""Write (or with --check, verify) `crates/doc-lookup/catalog/augmented_repos.json`: the repositories DOC adds to the data API's "Primary" answer, as the data API describes them.

DOC (`backend/doc/domain/resource_lookup.py`) adds six repositories by hand (`add_data_not_supplied_by_data_api`) and one language, `bg`, by a second query
(`fetch_non_primary_source_data`). The Rust platform adds those six, and **one more of its own, `WA-Catalog/zh_cuv`** (`RUST_ONLY` below: a deliberate, Rust-only visibility
addition, see `platform-rs/docs/AUGMENTED.md`). The Rust platform does not copy their metadata. This file holds:

* `wanted`: the short literal list of DOC's policy (`WANTED` below): which repository URLs DOC wants, the one resource type the API names differently
  (`en_tn_condensed` is `tn` in the API and `tn-condensed` in DOC), and which row also gives its language to the language lists (`bg_bpb`: `bg` has no Primary content).
* `_query`: the exact query the platform sends at runtime, by repository URL (`repo_url: {_in: [wanted]}`); nothing else is ever asked for with it.
* `rows`: what the API answered on `_date` for those URLs (language name, national name, direction, resource type), in the order of `wanted`. The platform serves
  these rows when the live query fails (and logs a finding), so the list is never emptied.

Source of the rows, two ways, both producing the same bytes for the same rows:

* `--pages FILE`: a saved GraphQL response (`{"data": {"git_repo": [...]}}`). This is what CI and the tests use: **CI never calls the live API.**
* `--live`: ask the API once (read only). Needs `USER_AGENT_STR` and `X_REQUESTED_WITH_VALUE` in the environment (DOC's two headers, names from `backend/doc/config.py`;
  the values are never printed).

`--date YYYY-MM-DD` is required with a source (never taken from the clock). `--out FILE` is where to write (default: the catalog file).

`--check` writes nothing. With a source it fails when `--out` is not what those rows give. Without one it checks the committed file against itself and against DOC:
the query is the one `WANTED` gives, `wanted` is `WANTED`, every wanted URL has a row, and **the list matches the Python list** (read with `ast`; nothing of DOC
is imported): same URLs in the same order, same language code, English name, direction and resource type for each; the national name must also match except for
the one named, deliberate difference (`DELIBERATE`: the literal "Bahasa Indonesian" against the API's "Bahasa Indonesia"). A change to Python's list fails this check.
The entries of `RUST_ONLY` follow Python's six, are marked `"rust_only": true` in the file, and are verified separately: each must be the last rows, must have the
resource type and language `RUST_ONLY` names, and must **not** be in Python's list (when Python adds one, it moves to the compared list and the Rust-only mark goes).

mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import ast
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RS = ROOT / "platform-rs"
PYTHON_SRC = ROOT / "backend" / "doc" / "domain" / "resource_lookup.py"
DEFAULT_OUT = RS / "crates" / "doc-lookup" / "catalog" / "augmented_repos.json"
URL = "https://api.bibleineverylanguage.org/v1/graphql"
BASE = "https://content.bibletranslationtools.org"

# DOC's policy, the only literal: (repo URL, DOC resource type when the API names it differently or None, row also feeds the language lists).
# These six are Python's `add_data_not_supplied_by_data_api` list, in its order; `--check` holds them equal to it.
PYTHON_WANTED: tuple[tuple[str, str | None, bool], ...] = (
    (f"{BASE}/WA-Catalog/bg_bpb", None, True),
    (f"{BASE}/WycliffeAssociates/en_tn_condensed", "tn-condensed", False),
    (f"{BASE}/WA-Catalog/id_tbi", None, False),
    (f"{BASE}/WA-Catalog/id_ayt", None, False),
    (f"{BASE}/WA-Catalog/id_tq", None, False),
    (f"{BASE}/WA-Catalog/id_tw", None, False),
)
# Rust only, deliberate and not in Python's list: the repositories the Rust platform offers on top of DOC's six, so that a language with Bible text under a
# non-Primary catalog status is not left with an empty column (`zh`: the Chinese Union Version, status Active; the same kind of addition as `bg`/`id`).
# Licensing is NOT confirmed; pulling one back is deleting its line here and refreshing the file. Each: (URL, resource type, language code, English name, direction).
RUST_ONLY: tuple[tuple[str, str, str, str, str], ...] = ((f"{BASE}/WA-Catalog/zh_cuv", "cuv", "zh", "Chinese", "ltr"),)
WANTED: tuple[tuple[str, str | None, bool], ...] = PYTHON_WANTED + tuple((u, None, False) for u, *_ in RUST_ONLY)
# The deliberate differences from Python's literals: (language code, Python's national name) -> what the API says and the platform now uses.
DELIBERATE: dict[tuple[str, str], str] = {("id", "Bahasa Indonesian"): "Bahasa Indonesia"}
RUST_ONLY_URLS = tuple(e[0] for e in RUST_ONLY)
LANG_KEYS = ("english_name", "ietf_code", "national_name", "direction")


def build_query(urls: list[str]) -> str:
    """The query text, laid out like DOC's two queries; the Rust side builds the same bytes (a test holds them equal)."""
    listed = ", ".join(json.dumps(u) for u in urls)
    return (
        "\nquery MyQuery {\n  git_repo(\n    where: {repo_url: {_in: [" + listed + "]}}\n  ) {\n    repo_url\n    content {\n      resource_type\n"
        "      language {\n        english_name\n        ietf_code\n        national_name\n        direction\n      }\n    }\n  }\n}\n    "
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


def response_rows(body: object, what: str) -> list[object]:
    top = as_dict(body, what)
    if "errors" in top:
        raise SystemExit(f"{what}: the API answered with errors: {top['errors']}")
    data = as_dict(top.get("data"), f"{what}: data")
    return as_list(data.get("git_repo"), f"{what}: data.git_repo")


def snapshot_rows(rows: list[object]) -> list[dict[str, object]]:
    """One row per wanted URL, in the order of `WANTED`. A missing URL, a repeated one, one nobody asked for, or a bad row stops the run: nothing is written half-checked."""
    by_url: dict[str, dict[str, object]] = {}
    wanted_urls = [w[0] for w in WANTED]
    for i, raw in enumerate(rows):
        row = as_dict(raw, f"row {i}")
        url = as_str(row.get("repo_url"), f"row {i}: repo_url")
        if url not in wanted_urls:
            raise SystemExit(f"row {i}: {url} was not asked for")
        if url in by_url:
            raise SystemExit(f"row {i}: {url} is repeated")
        content = as_dict(row.get("content"), f"row {i}: content")
        lang = as_dict(content.get("language"), f"row {i}: language")
        api_type = as_str(content.get("resource_type"), f"row {i}: resource_type")
        language = {k: as_str(lang.get(k), f"row {i}: language.{k}") for k in LANG_KEYS}
        if language["direction"] not in ("ltr", "rtl"):
            raise SystemExit(f"row {i}: direction {language['direction']!r} is not ltr or rtl")
        by_url[url] = {"repo_url": url, "api_resource_type": api_type, "language": language}
    missing = [u for u in wanted_urls if u not in by_url]
    if missing:
        raise SystemExit(f"the API gave no row for {missing}")
    out: list[dict[str, object]] = []
    for url, override, _ in WANTED:
        row = by_url[url]
        out.append({"repo_url": url, "resource_type": override or row["api_resource_type"], **{k: v for k, v in row.items() if k != "repo_url"}})
    return out


def render(rows: list[dict[str, object]], date: str) -> str:
    """The file's text; always the same bytes for the same input."""
    urls = [w[0] for w in WANTED]
    lines = ["{"]
    head = [
        ("_source", f"{URL} (table git_repo; read only; DOC's two headers, no login)"),
        ("_query", build_query(urls)),
        ("_date", date),
        (
            "_note",
            "wanted is DOC's policy (ci/refresh_augmented_repos.py WANTED); resource_type overrides the API's only where DOC names the type differently; language_row marks the row whose "
            "language also goes into the language lists; rust_only marks a repository the Rust platform adds on its own (not in DOC's list; see docs/AUGMENTED.md). rows is what the API "
            "answered on _date, served when the live query fails. The rows that are not rust_only are checked against backend/doc/domain/resource_lookup.py add_data_not_supplied_by_data_api by `--check`.",
        ),
    ]
    for key, value in head:
        lines.append(f"  {json.dumps(key)}: {json.dumps(value, ensure_ascii=False)},")
    lines.append('  "wanted": [')
    for i, (url, override, language_row) in enumerate(WANTED):
        entry: dict[str, object] = {"repo_url": url}
        if override:
            entry["resource_type"] = override
        if language_row:
            entry["language_row"] = True
        if url in RUST_ONLY_URLS:
            entry["rust_only"] = True
        lines.append(f"    {json.dumps(entry, ensure_ascii=False)}{',' if i + 1 < len(WANTED) else ''}")
    lines.append("  ],")
    lines.append('  "rows": [')
    for i, row in enumerate(rows):
        lines.append(f"    {json.dumps(row, ensure_ascii=False)}{',' if i + 1 < len(rows) else ''}")
    lines.append("  ]")
    lines.append("}")
    return "\n".join(lines) + "\n"


def fetch_live() -> list[object]:
    """One request (curl: the API's front door refuses Python's default client). The header values come from the environment and are not printed."""
    agent = os.environ.get("USER_AGENT_STR", "")
    xrw = os.environ.get("X_REQUESTED_WITH_VALUE", "")
    if not agent or not xrw:
        raise SystemExit("--live needs USER_AGENT_STR and X_REQUESTED_WITH_VALUE in the environment (DOC's two headers)")
    body = json.dumps({"query": build_query([w[0] for w in WANTED])})
    done = subprocess.run(
        ["curl", "-sS", "--fail", "-m", "120", "-A", agent, "-H", f"X-Requested-With: {xrw}", "-H", "content-type: application/json", "--data", body, URL],
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode != 0:
        raise SystemExit(f"curl failed ({done.returncode})")
    return response_rows(json.loads(done.stdout), "live answer")


# ------------------------------------------------------------------ the drift check against Python


def _const_str(node: ast.expr) -> str | None:
    return node.value if isinstance(node, ast.Constant) and isinstance(node.value, str) else None


def python_entries(path: Path) -> list[dict[str, str]]:
    """DOC's six literal entries, in order: url, resource_type, and the language's four fields (`ast` only: literals, no import of DOC)."""
    tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
    func = next((n for n in ast.walk(tree) if isinstance(n, ast.FunctionDef) and n.name == "add_data_not_supplied_by_data_api"), None)
    if func is None:
        raise SystemExit(f"{path}: no add_data_not_supplied_by_data_api")
    langs: dict[str, dict[str, str]] = {}
    extra: ast.expr | None = None
    for stmt in func.body:
        if not isinstance(stmt, ast.Assign) or len(stmt.targets) != 1 or not isinstance(stmt.targets[0], ast.Name):
            continue
        name = stmt.targets[0].id
        if name == "extra_entries":
            extra = stmt.value
        elif isinstance(stmt.value, ast.Call) and isinstance(stmt.value.func, ast.Name) and stmt.value.func.id == "Language":
            fields: dict[str, str] = {}
            for kw in stmt.value.keywords:
                if kw.arg is None:
                    continue
                if kw.arg == "direction":
                    if not (isinstance(kw.value, ast.Attribute) and isinstance(kw.value.value, ast.Name) and kw.value.value.id == "LangDirEnum"):
                        raise SystemExit(f"{path}: {name}: direction is not LangDirEnum.X")
                    fields["direction"] = kw.value.attr.lower()
                else:
                    text = _const_str(kw.value)
                    if text is None:
                        raise SystemExit(f"{path}: {name}.{kw.arg} is not a string literal")
                    fields[kw.arg] = text
            langs[name] = fields
    if not isinstance(extra, ast.List):
        raise SystemExit(f"{path}: extra_entries is not a list literal")
    out: list[dict[str, str]] = []
    for call in extra.elts:
        if not (isinstance(call, ast.Call) and len(call.args) == 3):
            raise SystemExit(f"{path}: an extra_entries item is not make_entry(url, type, lang)")
        url_call, rtype, lang = call.args
        if not (isinstance(url_call, ast.Call) and len(url_call.args) == 1):
            raise SystemExit(f"{path}: an extra_entries url is not HttpUrl('...')")
        url, rt = _const_str(url_call.args[0]), _const_str(rtype)
        if url is None or rt is None or not isinstance(lang, ast.Name) or lang.id not in langs:
            raise SystemExit(f"{path}: an extra_entries item is not literal")
        out.append({"repo_url": url, "resource_type": rt, **langs[lang.id]})
    return out


def python_bg_query_is_bg(path: Path) -> bool:
    """Python's second query still asks for language `bg` (the `language_row` of the list)."""
    tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
    func = next((n for n in ast.walk(tree) if isinstance(n, ast.FunctionDef) and n.name == "fetch_non_primary_source_data"), None)
    if func is None:
        return False
    texts = [n.value for n in ast.walk(func) if isinstance(n, ast.Constant) and isinstance(n.value, str)]
    return any('ietf_code: {_eq: "bg"}' in t for t in texts)


def drift(snapshot: dict[str, object], python: Path) -> list[str]:
    """Every way the committed file differs from DOC's Python list; empty when they agree (up to `DELIBERATE`)."""
    problems: list[str] = []
    py = python_entries(python)
    all_rows = [as_dict(r, "row") for r in as_list(snapshot.get("rows"), "rows")]
    # the Rust-only rows are the last ones and are checked on their own (below); the rest is Python's list
    rows = [r for r in all_rows if str(r["repo_url"]) not in RUST_ONLY_URLS]
    now_python = [u for u in RUST_ONLY_URLS if u in [e["repo_url"] for e in py]]
    if now_python:
        return [f"{u} is now in Python's list: it is no longer Rust-only (move it to PYTHON_WANTED, in Python's order)" for u in now_python]
    if [e["repo_url"] for e in py] != [str(r["repo_url"]) for r in rows]:
        return [f"the URLs differ: Python has {[e['repo_url'] for e in py]}, the snapshot {[r['repo_url'] for r in rows]}"]
    if [str(r["repo_url"]) for r in all_rows[len(rows):]] != list(RUST_ONLY_URLS):
        problems.append(f"the Rust-only rows {list(RUST_ONLY_URLS)} are not the last rows of the snapshot")
    for url, rtype, code, english, direction in RUST_ONLY:
        mine = next((r for r in all_rows if str(r["repo_url"]) == url), None)
        if mine is None:
            problems.append(f"{url}: Rust-only row missing")
            continue
        lang = as_dict(mine["language"], "language")
        if str(mine["resource_type"]) != rtype or (str(lang["ietf_code"]), str(lang["english_name"]), str(lang["direction"])) != (code, english, direction):
            problems.append(f"{url}: expected {rtype}/{code}/{english}/{direction}, the snapshot has {mine['resource_type']}/{lang['ietf_code']}/{lang['english_name']}/{lang['direction']}")
    for e, r in zip(py, rows, strict=True):
        lang = as_dict(r["language"], "language")
        url = e["repo_url"]
        if str(r["resource_type"]) != e["resource_type"]:
            problems.append(f"{url}: type {r['resource_type']!r} against Python's {e['resource_type']!r}")
        for key in ("ietf_code", "english_name", "direction"):
            if str(lang[key]) != e[key]:
                problems.append(f"{url}: {key} {lang[key]!r} against Python's {e[key]!r}")
        want_national = DELIBERATE.get((e["ietf_code"], e["national_name"]), e["national_name"])
        if str(lang["national_name"]) != want_national:
            problems.append(f"{url}: national_name {lang['national_name']!r} against Python's {e['national_name']!r} (allowed difference: {want_national!r})")
    flagged = [str(as_dict(r["language"], "language")["ietf_code"]) for r, w in zip(all_rows, WANTED, strict=True) if w[2]]
    if flagged != ["bg"] or not python_bg_query_is_bg(python):
        problems.append(f"the language_row rows are {flagged}, or Python's second query no longer asks for bg")
    return problems


def check_committed(path: Path, python: Path) -> list[str]:
    snap = as_dict(json.loads(path.read_text(encoding="utf-8")), str(path))
    problems: list[str] = []
    if snap.get("_query") != build_query([w[0] for w in WANTED]):
        problems.append("_query is not the query WANTED gives")
    want = [{"repo_url": u, **({"resource_type": o} if o else {}), **({"language_row": True} if lr else {}), **({"rust_only": True} if u in RUST_ONLY_URLS else {})} for u, o, lr in WANTED]
    if snap.get("wanted") != want:
        problems.append("wanted is not WANTED")
    if snap.get("rows") is None or len(as_list(snap.get("rows"), "rows")) != len(WANTED):
        problems.append("rows: not one row per wanted URL")
        return problems
    return problems + drift(snap, python)


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0] if __doc__ else "")
    src = ap.add_mutually_exclusive_group()
    src.add_argument("--pages", nargs="+", type=Path, help="saved GraphQL responses (what CI and the tests use)")
    src.add_argument("--live", action="store_true", help="ask the live API once (never in CI)")
    ap.add_argument("--date", help="YYYY-MM-DD, the day the rows were read (never taken from the clock)")
    ap.add_argument("--out", type=Path, default=DEFAULT_OUT)
    ap.add_argument("--python", type=Path, default=PYTHON_SRC, help="DOC's resource_lookup.py (for the drift check)")
    ap.add_argument("--check", action="store_true", help="write nothing; fail if --out is stale or differs from DOC's Python list")
    args = ap.parse_args(argv)
    has_source = args.live or args.pages
    if has_source:
        d = args.date or ""
        if len(d) != 10 or d[4] != "-" or d[7] != "-" or not (d[:4] + d[5:7] + d[8:]).isdigit():
            raise SystemExit("--date YYYY-MM-DD is required with a source")
        rows: list[object] = fetch_live() if args.live else [r for p in args.pages for r in response_rows(json.loads(p.read_text(encoding="utf-8")), str(p))]
        snap_rows = snapshot_rows(rows)
        text = render(snap_rows, d)
        problems = drift(as_dict(json.loads(text), "new file"), args.python)
        if problems:
            for p in problems:
                print(f"drift: {p}", file=sys.stderr)
            return 1
        if args.check:
            have = args.out.read_text(encoding="utf-8") if args.out.exists() else ""
            if have != text:
                print(f"{args.out}: is not what these rows give", file=sys.stderr)
                return 1
            print(f"{args.out}: up to date")
            return 0
        args.out.write_text(text, encoding="utf-8")
        print(f"wrote {args.out}: {len(snap_rows)} rows")
        return 0
    if not args.check:
        raise SystemExit("give --pages or --live, or --check")
    if not args.out.exists():
        print(f"{args.out}: missing", file=sys.stderr)
        return 1
    problems = check_committed(args.out, args.python)
    for p in problems:
        print(f"{args.out}: {p}", file=sys.stderr)
    if problems:
        return 1
    print(f"{args.out}: consistent with WANTED and with {args.python.name}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
