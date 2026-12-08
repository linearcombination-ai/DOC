"""The named allowance `usfm-repair-off`: DOC's Python stack repairs defective USFM, the Rust stack does not (captain's decision).

Six documents of `tests/e2e/doc/test_dynamic_usfm_fixes.py::test_known_defective_usfm_cases` have no verse in the source text until it is repaired
(a book whose verse markers are glued to the words, or missing). DOC's stack repairs them and the test finds `class="versemarker"`; the Rust stack
shows the text as it is and reports the defect as a finding in `<key>.findings.json`, so those six cannot pass on it. They are skipped, by name,
on the Rust stack's runs (`e2e_remote`) and in the catalogue the native suite runs (`record_catalogue`), so both sides agree and the table says
how many. The other 198 documents of that test (it lists 204) pass without repair. DOC's own run is not touched.

mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import pytest

NAME = "usfm-repair-off"
REASON = f"{NAME}: DOC does not repair USFM; this document has no verses until the source is repaired, the defect is reported as a finding"
TEST = "tests/e2e/doc/test_dynamic_usfm_fixes.py::test_known_defective_usfm_cases"
CASES = ("gwg-reg-php", "iba-x-ibanempran-reg-2co", "iba-x-ibanempran-reg-eph", "iba-x-ibanempran-reg-jud", "ruc-reg-1ti", "scg-x-mayau-reg-luk")
IDS = frozenset(f"{TEST}[{case}]" for case in CASES)


def apply(items: list[pytest.Item]) -> int:
    """Marks the six documents as skipped, by name; returns how many were found."""
    n = 0
    for item in items:
        if item.nodeid in IDS:
            item.add_marker(pytest.mark.skip(reason=REASON))
            n += 1
    return n
