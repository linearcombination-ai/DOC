"""`ci/verse_designator_scan.py`: the classes of what stands straight after a verse number, the port of the detector and of the display split, and a scan of a directory made in code (no network). Run from
platform-rs: `python -m pytest python/tests`. The port is checked against the real Rust functions by `--compare-rust` (the scratch crate of the report data/doc-rs-verse-designator-scan runs them on `--emit-fixture`).
mypy --strict clean, no typing.Any."""

from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "ci"))
import verse_designator_scan as vds  # noqa: E402


def test_every_fixture_case_has_its_class() -> None:
    assert vds.self_test() == []


def test_the_detector_misses_a_glued_range_and_a_one_letter_word_and_flags_a_glued_word() -> None:
    assert vds.detector_flags("7", "The")
    assert vds.detector_flags("14", "Ɖeka")
    assert not vds.detector_flags("10", "-11Ɛword")  # a glued range: the tail starts with `-`
    assert not vds.detector_flags("5", "I")  # one letter
    assert not vds.detector_flags("2", '"Text')  # punctuation
    assert not vds.detector_flags("5", "a")  # a segment letter


def test_the_split_moves_everything_after_the_number_or_range_into_the_text() -> None:
    assert vds.split_designator("4a") == ("4", "a")
    assert vds.split_designator("10-11Ɛword") == ("10-11", "Ɛword")
    assert vds.split_designator("5,6") == ("5", ",6")
    assert vds.split_designator("5a-6b") == ("5", "a-6b")
    assert vds.split_designator("5") == ("5", "")


def test_a_narrowed_split_loses_a_segment_verse_and_keeps_a_bridge() -> None:
    seg = vds.model_verse("4", "a")
    assert vds.lookup([seg], "4", True) is seg  # now: the label is `4`
    assert vds.lookup([seg], "4", False) is None  # narrowed: the label stays `4a`, a hull of one number is no bridge
    bridge = vds.model_verse("10", "-11Ɛword")
    assert vds.lookup([bridge], "10", False) is bridge  # a bridge is found by the numbers it holds


def test_scan_text_counts_each_class(tmp_path: Path) -> None:
    text = "\\id JUD\n\\c 1\n\\p\n\\v 1 a\n\\v 2a b\n\\v 3-4 c\n\\v 5The d\n\\v 6-7Word e\n\\v 8\"Text f\n\\v 9. g\n\\v 10‏ h\n\\v Then i\n"
    (tmp_path / "xx_ulb").mkdir()
    (tmp_path / "xx_ulb" / "66-JUD.usfm").write_text(text, encoding="utf-8")
    r = vds.scan_dir("xx", "ulb", "https://example.org/x/xx_ulb", tmp_path / "xx_ulb")
    got = {k: t.verses for k, t in r.scope.by_class.items()}
    assert got == {"a": 3, "c": 1, "d": 1, "e": 1, "f": 1, "g": 1, "h": 1}
    assert r.scope.by_class["c"].detector_flags == 1 and r.scope.by_class["d"].detector_flags == 0
    assert r.scope.by_class["a"].lost == 1  # `2a`: found now, not found when narrowed
