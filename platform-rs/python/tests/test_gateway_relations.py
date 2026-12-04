"""Tests of `ci/refresh_gateway_relations.py` on the small saved responses in `crates/doc-l10n/tests/fixtures/gateway_relations/` (CI never calls the live API).
mypy --strict clean, no typing.Any."""

from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "ci"))
import refresh_gateway_relations as r  # noqa: E402

FIX = Path(__file__).resolve().parent.parent.parent / "crates" / "doc-l10n" / "tests" / "fixtures" / "gateway_relations"
PAGES = [FIX / "page1.json", FIX / "page2.json"]
COMMITTED = r.DEFAULT_OUT


def rows_of(paths: list[Path]) -> list[object]:
    out: list[object] = []
    for p in paths:
        out.extend(r.page_rows(json.loads(p.read_text(encoding="utf-8")), str(p)))
    return out


def row(gate: str, dep: str) -> dict[str, object]:
    return {
        "gateway_language_ietf": gate,
        "dependent_language_ietf": dep,
        "gateway_language": {"ietf_code": gate, "english_name": gate, "iso6393": gate},
        "dependent_language": {"ietf_code": dep, "english_name": dep, "iso6393": dep},
    }


def test_the_fixture_gives_the_expected_file_byte_for_byte() -> None:
    rel, count = r.relations(rows_of(PAGES))
    assert r.render(rel, count, "2026-12-04") == (FIX / "expected.json").read_text(encoding="utf-8")
    assert (count, len(rel)) == (34, 21)


def test_the_run_is_deterministic_and_does_not_depend_on_the_order_of_pages_or_rows() -> None:
    a = r.render(*r.relations(rows_of(PAGES)), "2026-12-04")
    b = r.render(*r.relations(rows_of(PAGES)), "2026-12-04")
    c = r.render(*r.relations(rows_of(list(reversed(PAGES)))), "2026-12-04")
    d = r.render(*r.relations(list(reversed(rows_of(PAGES)))), "2026-12-04")
    assert a == b == c == d


def test_gateways_are_in_plain_code_order_whatever_the_servers_collation() -> None:
    # a database collation may put `arb` before `ar-x-dcv`; the file puts them in byte order ('-' sorts before 'b')
    rel, _ = r.relations([row("arb", "q"), row("ar-x-dcv", "q"), row("ar", "q")])
    assert rel == {"q": ["ar", "ar-x-dcv", "arb"]}


def test_main_writes_and_checks_without_the_network(tmp_path: Path) -> None:
    out = tmp_path / "snap.json"
    args = ["--pages", str(PAGES[0]), str(PAGES[1]), "--date", "2026-12-04", "--out", str(out)]
    assert r.main(args) == 0
    assert out.read_text(encoding="utf-8") == (FIX / "expected.json").read_text(encoding="utf-8")
    assert r.main([*args, "--check"]) == 0
    out.write_text(out.read_text(encoding="utf-8").replace('"aao": ["ar", "arb"]', '"aao": ["arb", "ar"]'), encoding="utf-8")
    assert r.main([*args, "--check"]) == 1, "a hand-edited file is caught"
    assert r.main([*args[:-2], "--out", str(tmp_path / "missing.json"), "--check"]) == 1


def test_bad_data_stops_the_run_with_nothing_written(tmp_path: Path) -> None:
    bad_rows: list[list[object]] = [
        [row("a", "a")],
        [row("a", "b"), row("a", "b")],
        [{**row("a", "b"), "gateway_language_ietf": "z"}],
        [{**row("a", "b"), "dependent_language": {"ietf_code": "c"}}],
        [{"gateway_language_ietf": "a"}],
    ]
    for rows in bad_rows:
        with pytest.raises(SystemExit):
            r.relations(rows)
    errors = tmp_path / "errors.json"
    errors.write_text(json.dumps({"errors": [{"message": "x"}]}), encoding="utf-8")
    out = tmp_path / "out.json"
    with pytest.raises(SystemExit):
        r.main(["--pages", str(errors), "--date", "2026-12-04", "--out", str(out)])
    assert not out.exists()
    with pytest.raises(SystemExit):
        r.main(["--pages", str(PAGES[0]), "--date", "yesterday", "--out", str(out)])


def test_the_committed_snapshot_has_its_own_header_numbers_and_the_order_the_script_writes() -> None:
    body = json.loads(COMMITTED.read_text(encoding="utf-8"))
    rel = {str(k): [str(g) for g in v] for k, v in body["relations"].items()}
    assert body["_rows"] == sum(len(v) for v in rel.values())
    assert body["_dependents"] == len(rel)
    assert body["_gateways"] == len({g for v in rel.values() for g in v})
    assert body["_query"] == r.QUERY and body["_source"].startswith(r.URL)
    # re-rendering what the file holds gives the file: the format and the order are the script's
    assert r.render(rel, body["_rows"], body["_date"]) == COMMITTED.read_text(encoding="utf-8")
