"""Tests of `ci/refresh_gateway_flags.py` on the saved API responses in `crates/doc-l10n/tests/fixtures/gateway_flags/` (CI never calls the live API): the committed snapshot and the
committed content-language list are exactly what the saved responses give, and a bad response writes nothing. mypy --strict clean, no typing.Any."""

from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "ci"))
import refresh_gateway_flags as r  # noqa: E402

FIX = r.FIXTURES
FLAGS_RESPONSE = FIX / "flags_response.json"
CONTENT_RESPONSE = FIX / "content_response.json"
DATE = "2026-12-05"


def flag_row(code: str, direction: str = "ltr", gateway: bool = True) -> dict[str, object]:
    return {"ietf_code": code, "english_name": code.upper(), "national_name": code, "direction": direction, "wa_language_metadata": {"is_gateway": gateway}}


def test_the_saved_responses_give_the_committed_files_byte_for_byte() -> None:
    found = r.flags(r.language_rows(json.loads(FLAGS_RESPONSE.read_text(encoding="utf-8")), "flags"))
    codes = r.content_languages(r.language_rows(json.loads(CONTENT_RESPONSE.read_text(encoding="utf-8")), "content"))
    assert r.render_flags(found, DATE) == r.FLAGS_OUT.read_text(encoding="utf-8")
    assert r.render_content(codes, DATE) == r.CONTENT_OUT.read_text(encoding="utf-8")
    assert (len(found), len(codes)) == (37, 1031)
    assert "en" in found and "ur-deva" in found


def test_main_checks_the_committed_files_without_the_network_and_notices_a_different_date(tmp_path: Path) -> None:
    ok = ["--flags-response", str(FLAGS_RESPONSE), "--content-response", str(CONTENT_RESPONSE), "--date", DATE]
    assert r.main([*ok, "--check"]) == 0
    assert r.main(["--flags-response", str(FLAGS_RESPONSE), "--content-response", str(CONTENT_RESPONSE), "--date", "2026-12-06", "--check"]) == 1
    out, content_out = tmp_path / "flags.json", tmp_path / "content.json"
    assert r.main([*ok, "--out", str(out), "--content-out", str(content_out)]) == 0
    assert out.read_text(encoding="utf-8") == r.FLAGS_OUT.read_text(encoding="utf-8")
    assert content_out.read_text(encoding="utf-8") == r.CONTENT_OUT.read_text(encoding="utf-8")


def test_the_run_does_not_depend_on_the_order_of_the_rows() -> None:
    rows: list[object] = [flag_row("fr"), flag_row("am"), flag_row("en")]
    assert r.render_flags(r.flags(rows), DATE) == r.render_flags(r.flags(list(reversed(rows))), DATE)
    assert list(r.flags(rows)) == ["am", "en", "fr"]


@pytest.mark.parametrize(
    "rows",
    [
        [],
        [flag_row("fr"), flag_row("fr")],
        [flag_row("fr", gateway=False)],
        [flag_row("fr", direction="up")],
        [{"ietf_code": "", "english_name": "x", "national_name": "x", "direction": "ltr", "wa_language_metadata": {"is_gateway": True}}],
        [{"ietf_code": "fr", "english_name": "French", "national_name": "Français", "direction": "ltr"}],
    ],
)
def test_a_bad_flag_response_writes_nothing(rows: list[object]) -> None:
    with pytest.raises(SystemExit):
        r.flags(rows)


def test_an_error_response_or_a_missing_table_stops_the_run() -> None:
    with pytest.raises(SystemExit):
        r.language_rows({"errors": [{"message": "x"}]}, "x")
    with pytest.raises(SystemExit):
        r.language_rows({"data": {}}, "x")
    with pytest.raises(SystemExit):
        r.content_languages([])
    with pytest.raises(SystemExit):
        r.content_languages([{"ietf_code": "aa"}, {"ietf_code": "aa"}])


def test_the_date_is_validated_and_live_cannot_be_checked() -> None:
    with pytest.raises(SystemExit):
        r.main(["--flags-response", str(FLAGS_RESPONSE), "--content-response", str(CONTENT_RESPONSE), "--date", "05-12-2026"])
    with pytest.raises(SystemExit):
        r.main(["--live", "--date", DATE, "--check"])
    with pytest.raises(SystemExit):
        r.main(["--flags-response", str(FLAGS_RESPONSE), "--date", DATE])
