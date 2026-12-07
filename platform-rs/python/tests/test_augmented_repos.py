"""Tests of `ci/refresh_augmented_repos.py` on a saved response (`crates/doc-lookup/tests/fixtures/augmented/`): CI never calls the live API.
They also hold the drift check against DOC's Python list. mypy --strict clean, no typing.Any."""

from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "ci"))
import refresh_augmented_repos as r  # noqa: E402

FIX = Path(__file__).resolve().parent.parent.parent / "crates" / "doc-lookup" / "tests" / "fixtures" / "augmented"
RESPONSE = FIX / "response.json"
EXPECTED = FIX / "expected.json"
DATE = "2026-12-07"


def response_rows() -> list[object]:
    return r.response_rows(json.loads(RESPONSE.read_text(encoding="utf-8")), "fixture")


def test_the_saved_response_gives_the_expected_file_byte_for_byte() -> None:
    assert r.render(r.snapshot_rows(response_rows()), DATE) == EXPECTED.read_text(encoding="utf-8")


def test_the_committed_snapshot_is_consistent_and_matches_pythons_list() -> None:
    assert r.check_committed(r.DEFAULT_OUT, r.PYTHON_SRC) == []
    assert r.DEFAULT_OUT.read_text(encoding="utf-8") == EXPECTED.read_text(encoding="utf-8"), "the committed file is what the fixture gives (a refresh changes both)"


def test_the_row_order_of_the_answer_does_not_matter() -> None:
    rows = response_rows()
    assert r.render(r.snapshot_rows(list(reversed(rows))), DATE) == r.render(r.snapshot_rows(rows), DATE)


def test_the_override_and_the_deliberate_difference() -> None:
    rows = {str(row["repo_url"]).rsplit("/", 1)[1]: row for row in r.snapshot_rows(response_rows())}
    assert rows["en_tn_condensed"]["resource_type"] == "tn-condensed" and rows["en_tn_condensed"]["api_resource_type"] == "tn"
    lang = rows["id_ayt"]["language"]
    assert isinstance(lang, dict) and lang["national_name"] == "Bahasa Indonesia", "the API's name, not Python's literal 'Bahasa Indonesian'"
    py = {e["repo_url"].rsplit("/", 1)[1]: e for e in r.python_entries(r.PYTHON_SRC)}
    assert py["id_ayt"]["national_name"] == "Bahasa Indonesian", "Python still has the literal"
    assert list(py) == ["bg_bpb", "en_tn_condensed", "id_tbi", "id_ayt", "id_tq", "id_tw"]


def test_the_rust_only_entry_is_checked_on_its_own() -> None:
    """`zh_cuv` is not in Python's list: the check accepts it as Rust-only, and complains when it is not the declared kind of row, or when Python adds it."""
    url = "https://content.bibletranslationtools.org/WA-Catalog/zh_cuv"
    assert r.RUST_ONLY_URLS == (url,)
    assert [w[0] for w in r.WANTED] == [w[0] for w in r.PYTHON_WANTED] + [url]
    assert url not in [e["repo_url"] for e in r.python_entries(r.PYTHON_SRC)], "Python still does not list it"
    snap = r.as_dict(json.loads(r.DEFAULT_OUT.read_text(encoding="utf-8")), "snapshot")
    assert r.drift(snap, r.PYTHON_SRC) == []
    assert [r.as_dict(w, "wanted").get("rust_only") for w in r.as_list(snap["wanted"], "wanted")] == [None] * 6 + [True]
    # the row says something else than RUST_ONLY: reported
    bad = json.loads(json.dumps(snap))
    bad["rows"][6]["resource_type"] = "ulb"
    assert any("zh_cuv" in p for p in r.drift(bad, r.PYTHON_SRC))
    bad = json.loads(json.dumps(snap))
    bad["rows"][6]["language"]["ietf_code"] = "zh-tw"
    assert any("zh_cuv" in p for p in r.drift(bad, r.PYTHON_SRC))


def test_python_adding_the_rust_only_repository_is_reported(tmp_path: Path) -> None:
    src = r.PYTHON_SRC.read_text(encoding="utf-8")
    marker = '        make_entry(\n            HttpUrl("https://content.bibletranslationtools.org/WA-Catalog/id_tw"),\n            "tw",\n            id_lang,\n        ),\n'
    assert src.count(marker) == 1
    entry = '        make_entry(\n            HttpUrl("https://content.bibletranslationtools.org/WA-Catalog/zh_cuv"),\n            "cuv",\n            id_lang,\n        ),\n'
    py = tmp_path / "added.py"
    py.write_text(src.replace(marker, marker + entry), encoding="utf-8")
    problems = r.check_committed(r.DEFAULT_OUT, py)
    assert any("no longer Rust-only" in p for p in problems), problems


def test_bad_answers_stop_the_run() -> None:
    good = response_rows()
    unwanted = {"repo_url": "https://content.bibletranslationtools.org/WA-Catalog/id_ulb", "content": {"resource_type": "ulb", "language": {"english_name": "x", "ietf_code": "id", "national_name": "x", "direction": "ltr"}}}
    null_language = {"repo_url": str(r.as_dict(good[0], "row")["repo_url"]), "content": {"resource_type": "bpb", "language": None}}
    for rows in (good[:6], [*good, unwanted], [*good, good[0]], [null_language, *good[1:]]):
        with pytest.raises(SystemExit):
            r.snapshot_rows(rows)
    bad_dir = json.loads(json.dumps(good))
    assert isinstance(bad_dir, list)
    bad_dir[0]["content"]["language"]["direction"] = "sideways"
    with pytest.raises(SystemExit):
        r.snapshot_rows(bad_dir)


def test_a_change_to_pythons_list_fails_the_check(tmp_path: Path) -> None:
    src = r.PYTHON_SRC.read_text(encoding="utf-8")
    edits = {
        "a url": ('"https://content.bibletranslationtools.org/WA-Catalog/id_tq"', '"https://content.bibletranslationtools.org/WA-Catalog/id_tqx"'),
        "a type": ('"tn-condensed",', '"tn-condensed2",'),
        "a name": ('english_name="Bulgarian"', 'english_name="Bulgarian2"'),
        "the bg query": ('ietf_code: {_eq: "bg"}', 'ietf_code: {_eq: "bgx"}'),
    }
    for what, (old, new) in edits.items():
        assert src.count(old) == 1, f"the test's edit for {what} must hit exactly once ({src.count(old)})"
        py = tmp_path / "resource_lookup.py"
        py.write_text(src.replace(old, new), encoding="utf-8")
        assert r.check_committed(r.DEFAULT_OUT, py), f"{what}: a change to Python's list must be reported"
    # an entry dropped from Python's list
    dropped = src.replace('''        make_entry(
            HttpUrl("https://content.bibletranslationtools.org/WA-Catalog/id_tw"),
            "tw",
            id_lang,
        ),
''', "")
    assert dropped != src
    py = tmp_path / "dropped.py"
    py.write_text(dropped, encoding="utf-8")
    assert r.check_committed(r.DEFAULT_OUT, py)


def test_main_writes_and_checks_without_the_network(tmp_path: Path) -> None:
    out = tmp_path / "snap.json"
    args = ["--pages", str(RESPONSE), "--date", DATE, "--out", str(out)]
    assert r.main(args) == 0
    assert out.read_text(encoding="utf-8") == EXPECTED.read_text(encoding="utf-8")
    assert r.main([*args, "--check"]) == 0
    out.write_text(out.read_text(encoding="utf-8").replace("Bahasa Indonesia", "Bahasa Indonesian"), encoding="utf-8")
    assert r.main([*args, "--check"]) == 1, "a hand-edited file is caught"
    assert r.main(["--check", "--out", str(tmp_path / "missing.json")]) == 1
    assert r.main(["--check"]) == 0, "the committed file passes the offline check CI runs"
