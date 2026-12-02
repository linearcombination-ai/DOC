"""The Python side of the Passages docx comparison: DOC's own `generate_docx` (`backend/passages/domain/document_generator.py`, python-docx and `html4docx`)
run on the passages DOC's Python built for the 15 requests of the core experiment (`fixtures/stet-passages/passages_oracle.json.gz`: `lang0_passages`,
`lang1_passages`), with the clock fixed to the one the oracle recorded. Writes `OUT_DIR/<request name>.docx`.

    python ci/passages_docx_oracle.py OUT_DIR        (from the repository root; needs backend/requirements.txt installed)

CI only: Python is the reference here and nowhere else. `ci/passages_docx_compare.py` compares these documents with the Rust writer's. Nothing of DOC is
modified; its settings are pointed at scratch directories before the first import (DOC builds a frozen settings object at import time).
"""

from __future__ import annotations

import datetime as dt
import gzip
import json
import os
import sys
import tempfile
from pathlib import Path

ROOT = Path(os.getcwd())
FIXTURE = ROOT / "platform-rs" / "fixtures" / "stet-passages" / "passages_oracle.json.gz"


def configure() -> None:
    scratch = Path(tempfile.mkdtemp(prefix="passages-oracle-"))
    for key, sub in (("RESOURCE_ASSETS_DIR", "assets"), ("WORKING_DIR", "work"), ("DOCUMENT_OUTPUT_DIR", "doc_out")):
        os.environ.setdefault(key, str(scratch / sub))
        Path(os.environ[key]).mkdir(parents=True, exist_ok=True)
    os.environ.setdefault("STET_DIR", str(ROOT / "backend" / "stet" / "data"))
    os.environ.setdefault("ASSET_CACHING_PERIOD", "1000000")
    sys.path.insert(0, str(ROOT / "backend"))


def main(argv: list[str]) -> int:
    out = Path(argv[1])
    out.mkdir(parents=True, exist_ok=True)
    configure()
    import passages.utils.docx_utils as docx_utils
    from passages.domain.document_generator import generate_docx
    from passages.domain.model import Passage
    from passages.reviewers_guide.model import BibleReference

    oracle = json.loads(gzip.open(FIXTURE, "rt", encoding="utf-8").read())
    made = 0
    for rec in oracle["requests"]:
        if "error" in rec:
            continue
        clock = dt.datetime.fromisoformat(rec["clock"])

        class Fixed(dt.datetime):
            @classmethod
            def now(cls, tz: dt.tzinfo | None = None) -> Fixed:  # type: ignore[override]
                return cls(clock.year, clock.month, clock.day, clock.hour, clock.minute, clock.second)

        docx_utils.datetime = Fixed  # type: ignore[attr-defined]

        def passages(items: list[dict[str, object]]) -> list[Passage]:
            return [
                Passage(reference=BibleReference(**p["reference"]), passage_text=p["passage_text"], localized_reference=p["localized_reference"], is_available=p["is_available"])  # type: ignore[arg-type]
                for p in items
            ]

        req = rec["request"]
        generate_docx(passages(rec["lang0_passages"]), passages(rec["lang1_passages"]), str(out / f"{rec['name']}.docx"), req["lang0_code"], req["lang0_name"], req["lang1_code"], req["lang1_name"])
        made += 1
    print(f"{made} documents written to {out}")
    return 0 if made == 15 else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
