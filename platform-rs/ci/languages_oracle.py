"""DOC's language list, computed by DOC's own Python functions, from saved data-API answers: the oracle for `crates/doc-app/tests/languages.rs`.

DOC's `lang_codes_and_names`, `add_data_not_supplied_by_data_api` (`backend/doc/domain/resource_lookup.py`) and `unique_tuples` (`backend/doc/utils/list_utils.py`)
are cut out of the source with `ast` and run unchanged, with small stand-ins for the data classes and the two fetch functions (nothing of DOC is imported, no
network). Inputs are saved GraphQL answers of DOC's two queries (`--primary FILE`, `--bg FILE`; the answer of the `bg` query is filtered like DOC filters it:
rows with a type and a language, and `"WA-Catalog"` in the URL).

`--out-dir DIR` writes the fixture the Rust test reads:

* `primary_languages.json`: the Primary answer reduced to one row per distinct (code, English name, national name, direction), in first-occurrence order of DOC's URL sort
  (the language list depends on nothing else, and keeps first-occurrence order, so the reduced answer gives the same list);
* `bg.json`: the `bg` answer as DOC's second query gives it;
* `expected.json`: `plain` (what DOC answers before any book-list request) and `after_book_list` (what DOC answers after one: `add_data_not_supplied_by_data_api`
  has appended its six entries to the cached Primary list, so the literal "Bahasa Indonesian" is a second Indonesian entry), each as `[code, name, is_gateway]`.

Not run in CI (it needs the saved live answers); the Rust test that reads its output is. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import ast
import json
import sys
from pathlib import Path
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parents[2]
RESOURCE_LOOKUP = ROOT / "backend" / "doc" / "domain" / "resource_lookup.py"
LIST_UTILS = ROOT / "backend" / "doc" / "utils" / "list_utils.py"
CONSTANTS = ROOT / "backend" / "doc" / "domain" / "constants.py"

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_gateways  # noqa: E402


def function_source(path: Path, name: str) -> str:
    text = path.read_text(encoding="utf-8")
    for node in ast.parse(text, filename=str(path)).body:
        if isinstance(node, ast.FunctionDef) and node.name == name:
            segment = ast.get_source_segment(text, node)
            if segment is None:
                break
            return segment
    raise SystemExit(f"{path}: no function {name}")


class Lang:
    def __init__(self, english_name: str, ietf_code: str, national_name: str, direction: str) -> None:
        self.english_name, self.ietf_code, self.national_name, self.direction = english_name, ietf_code, national_name, direction


class Entry:
    def __init__(self, repo_url: str, content: SimpleNamespace) -> None:
        self.repo_url, self.content = repo_url, content


def rows_of(path: Path) -> list[dict[str, object]]:
    body = json.loads(path.read_text(encoding="utf-8"))
    rows = body["data"]["git_repo"]
    if not isinstance(rows, list):
        raise SystemExit(f"{path}: git_repo is not a list")
    return [r for r in rows if isinstance(r, dict)]


def as_entries(rows: list[dict[str, object]], wa_catalog_only: bool) -> list[Entry]:
    """DOC's `valid_repos` filter, then the model: rows with a resource type and a language (and for the second query a WA-Catalog URL), sorted by URL."""
    out: list[Entry] = []
    for row in rows:
        content = row.get("content")
        if not isinstance(content, dict) or content.get("resource_type") is None or not isinstance(content.get("language"), dict):
            continue
        url = str(row["repo_url"])
        if wa_catalog_only and "WA-Catalog" not in url:
            continue
        lang = content["language"]
        out.append(Entry(url, SimpleNamespace(resource_type=str(content["resource_type"]), language=Lang(str(lang["english_name"]), str(lang["ietf_code"]), str(lang["national_name"]), str(lang["direction"])))))
    return sorted(out, key=lambda e: e.repo_url)


def doc_lists(primary: list[Entry], non_primary: list[Entry]) -> tuple[list[list[object]], list[list[object]]]:
    """(plain, after_book_list): DOC's own functions, run on these two answers."""
    gateways = frozenset(gen_gateways.doc_gateways(CONSTANTS))
    state = {"primary": primary, "non_primary": non_primary}
    ns: dict[str, object] = {
        "Sequence": list,
        "GATEWAY_LANGUAGES": gateways,
        "logger": SimpleNamespace(info=lambda *a, **k: None, exception=lambda *a, **k: None),
        "fetch_source_data": lambda: SimpleNamespace(git_repo=state["primary"]),
        "fetch_non_primary_source_data": lambda: SimpleNamespace(git_repo=state["non_primary"]),
        "RepoEntry": lambda repo_url, content: Entry(repo_url, content),
        "Content": lambda resource_type, language: SimpleNamespace(resource_type=resource_type, language=language),
        "Language": Lang,
        "LangDirEnum": SimpleNamespace(LTR="ltr"),
        "HttpUrl": lambda url: url,
        "T": object,
    }
    exec(function_source(LIST_UTILS, "unique_tuples"), ns)
    exec(function_source(RESOURCE_LOOKUP, "lang_codes_and_names").replace("Sequence[tuple[str, str, bool]]", "list").replace("frozenset[str]", "object"), ns)
    exec(function_source(RESOURCE_LOOKUP, "add_data_not_supplied_by_data_api"), ns)
    lang_codes_and_names = ns["lang_codes_and_names"]
    add = ns["add_data_not_supplied_by_data_api"]
    if not callable(lang_codes_and_names) or not callable(add):
        raise SystemExit("DOC's functions did not load")
    plain = [list(t) for t in lang_codes_and_names()]
    add(state["primary"])  # DOC mutates the cached list: the next language list sees the six entries
    after = [list(t) for t in lang_codes_and_names()]
    return plain, after


def reduced(rows: list[dict[str, object]]) -> list[dict[str, object]]:
    seen: set[tuple[str, str, str, str]] = set()
    out: list[dict[str, object]] = []
    for row in sorted(rows, key=lambda r: str(r["repo_url"])):  # DOC sorts by URL before the list is built, so first occurrence means first in that order
        content = row.get("content")
        if not isinstance(content, dict) or content.get("resource_type") is None or not isinstance(content.get("language"), dict):
            continue
        lang = content["language"]
        key = (str(lang["english_name"]), str(lang["ietf_code"]), str(lang["national_name"]), str(lang["direction"]))
        if key in seen:
            continue
        seen.add(key)
        out.append({"repo_url": f"https://content.example.org/WA-Catalog/{len(out):05d}_{lang['ietf_code']}_ulb", "content": {"resource_type": "ulb", "language": lang}})
    return out


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0] if __doc__ else "")
    ap.add_argument("--primary", type=Path, required=True)
    ap.add_argument("--bg", type=Path, required=True)
    ap.add_argument("--out-dir", type=Path, required=True)
    args = ap.parse_args(argv)
    primary_rows, bg_rows = rows_of(args.primary), rows_of(args.bg)
    small = reduced(primary_rows)
    plain, after = doc_lists(as_entries(small, False), as_entries(bg_rows, True))
    # the reduced answer must give the list the full answer gives
    full_plain, full_after = doc_lists(as_entries(primary_rows, False), as_entries(bg_rows, True))
    if (plain, after) != (full_plain, full_after):
        raise SystemExit("the reduced Primary answer does not give DOC's list: the reduction is wrong")
    args.out_dir.mkdir(parents=True, exist_ok=True)
    (args.out_dir / "primary_languages.json").write_text(json.dumps({"data": {"git_repo": small}}, ensure_ascii=False) + "\n", encoding="utf-8")
    (args.out_dir / "bg.json").write_text(json.dumps({"data": {"git_repo": bg_rows}}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    (args.out_dir / "expected.json").write_text(json.dumps({"plain": plain, "after_book_list": after}, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"primary rows {len(primary_rows)} -> {len(small)} distinct languages rows; DOC's list: {len(plain)} entries, after a book-list request {len(after)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
