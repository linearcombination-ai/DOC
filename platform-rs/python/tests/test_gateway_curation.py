"""Tests of `ci/draft_gateway_curation.py` on the small saved responses of `crates/doc-l10n/tests/fixtures/gateway_relations/` (no network).
mypy --strict clean, no typing.Any."""

from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "ci"))
import draft_gateway_curation as d  # noqa: E402

FIX = Path(__file__).resolve().parent.parent.parent / "crates" / "doc-l10n" / "tests" / "fixtures" / "gateway_relations"
REL = FIX / "expected.json"
CONTENT = FIX / "content.json"
EXPECTED = FIX / "expected_curation.json"


def args(out: Path, *more: str) -> list[str]:
    return ["--pages", str(CONTENT), "--relations", str(REL), "--date", "2026-12-04", "--out", str(out), *more]


def test_the_fixture_gives_the_expected_draft_byte_for_byte(tmp_path: Path) -> None:
    out = tmp_path / "c.json"
    assert d.main(args(out)) == 0
    assert out.read_text(encoding="utf-8") == EXPECTED.read_text(encoding="utf-8")
    assert d.main(args(out, "--check")) == 0


def test_it_is_marked_an_unreviewed_draft_with_a_place_for_the_reviewer() -> None:
    body = json.loads(EXPECTED.read_text(encoding="utf-8"))
    assert body["_status"] == "UNREVIEWED DRAFT"
    assert "_reviewed_by" in body and "_reviewed_on" in body and body["_reviewed_by"] is None


def test_order_is_largest_content_first_ties_by_code() -> None:
    rel: dict[str, object] = {"relations": {"x": ["a", "b", "c"]}}
    text = d.render(rel, {"a": 5, "b": 9, "c": 5}, "2026-12-04")
    assert '"a+b+c": ["b", "a", "c"]' in text


def test_a_reviewed_file_is_not_overwritten_without_force(tmp_path: Path) -> None:
    out = tmp_path / "c.json"
    assert d.main(args(out)) == 0
    out.write_text(out.read_text(encoding="utf-8").replace("UNREVIEWED DRAFT", "REVIEWED"), encoding="utf-8")
    before = out.read_text(encoding="utf-8")
    assert d.main(args(out)) == 2
    assert out.read_text(encoding="utf-8") == before
    assert d.main(args(out, "--force")) == 0
    assert "UNREVIEWED DRAFT" in out.read_text(encoding="utf-8")


def test_missing_counts_and_bad_input_stop_the_run(tmp_path: Path) -> None:
    with pytest.raises(SystemExit):
        d.render({"relations": {"x": ["a", "b"]}}, {"a": 1}, "2026-12-04")
    bad = tmp_path / "bad.json"
    bad.write_text(json.dumps({"errors": [{"message": "x"}]}), encoding="utf-8")
    with pytest.raises(SystemExit):
        d.contents([bad])
    with pytest.raises(SystemExit):
        d.main([*args(tmp_path / "o.json")[:-2], "--out", str(tmp_path / "o.json"), "--date", "soon"])


def test_the_committed_draft_names_every_combination_of_the_committed_snapshot() -> None:
    rel = json.loads(d.DEFAULT_REL.read_text(encoding="utf-8"))
    cur = json.loads(d.DEFAULT_OUT.read_text(encoding="utf-8"))
    assert list(cur["combinations"]) == list(d.combinations(rel["relations"]))
    assert len(cur["combinations"]) == 36
