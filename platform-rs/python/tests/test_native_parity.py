"""Tests of `ci/native_parity.py` on small junit files. mypy --strict clean, no typing.Any."""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "ci"))
import e2e_table  # noqa: E402
import native_parity  # noqa: E402

PY = """<testsuites><testsuite>
<testcase classname="tests.e2e.doc.test_api" name="test_a"/>
<testcase classname="tests.e2e.doc.test_api" name="test_b[x-y]"><skipped message="unconditional skip"/></testcase>
<testcase classname="tests.e2e.doc.test_api" name="test_c"/>
<testcase classname="" name="tests.e2e.doc.test_skipped_module"><skipped message="Skipping this module"/></testcase>
</testsuite></testsuites>"""

NATIVE = """<testsuites><testsuite>
<testcase classname="tests.e2e.doc.test_api" name="test_a"/>
<testcase classname="tests.e2e.doc.test_api" name="test_b[x-y]"><skipped message="x"/></testcase>
<testcase classname="tests.e2e.doc.test_api" name="test_c"/>
</testsuite></testsuites>"""


def load(tmp: Path, name: str, xml: str) -> dict[str, e2e_table.Outcome]:
    (tmp / name).mkdir()
    (tmp / name / "junit.xml").write_text(xml, encoding="utf-8")
    return e2e_table.load(tmp / name)


def test_same_table_passes(tmp_path: Path) -> None:
    text, mapping, same = native_parity.render(load(tmp_path, "p", PY), load(tmp_path, "n", NATIVE))
    assert same
    assert "Tests mapped one to one: 3 of 3" in text
    assert "test_skipped_module" in text
    assert "test_api.py::test_b[x-y]\tskipped\tskipped" in mapping


def test_a_difference_is_reported(tmp_path: Path) -> None:
    bad = NATIVE.replace('<testcase classname="tests.e2e.doc.test_api" name="test_c"/>', '<testcase classname="tests.e2e.doc.test_api" name="test_c"><failure message="boom"/></testcase>')
    text, _, same = native_parity.render(load(tmp_path, "p", PY), load(tmp_path, "n", bad))
    assert not same
    assert "test_c | passed | failed | boom" in text
