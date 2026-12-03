"""The Python side of the STET docx comparison: DOC's own `generate_docx` (`backend/stet/domain/document_generator.py`, python-docx and `html4docx`) run on the
`WordEntry` lists DOC's Python gave it for the 11 documents of the core experiment (`fixtures/stet-passages/stet_oracle.json.gz`, `docs.*.word_entries`), with
the clock fixed to the one the oracle recorded. Writes `OUT_DIR/<document name>.docx`.

    python ci/stet_docx_oracle.py OUT_DIR        (from the repository root; needs backend/requirements.txt installed)

CI only: Python is the reference here and nowhere else. `ci/stet_docx_compare.py` compares these documents with the Rust writer's. Nothing of DOC is modified;
its settings are pointed at scratch directories before the first import (DOC builds a frozen settings object at import time).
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
FIXTURE = ROOT / "platform-rs" / "fixtures" / "stet-passages" / "stet_oracle.json.gz"
EXPECTED = 11

Json = dict[str, object]


def configure() -> None:
    scratch = Path(tempfile.mkdtemp(prefix="stet-oracle-"))
    for key, sub in (("RESOURCE_ASSETS_DIR", "assets"), ("WORKING_DIR", "work"), ("DOCUMENT_OUTPUT_DIR", "doc_out")):
        os.environ.setdefault(key, str(scratch / sub))
        Path(os.environ[key]).mkdir(parents=True, exist_ok=True)
    os.environ.setdefault("STET_DIR", str(ROOT / "backend" / "stet" / "data"))
    os.environ.setdefault("ASSET_CACHING_PERIOD", "1000000")
    sys.path.insert(0, str(ROOT / "backend"))


def obj(value: object) -> Json:
    assert isinstance(value, dict)
    return {str(k): v for k, v in value.items()}


def items(value: object) -> list[object]:
    assert isinstance(value, list)
    return list(value)


def text(value: object) -> str:
    assert isinstance(value, str)
    return value


def number(value: object) -> int:
    assert isinstance(value, int)
    return value


def main(argv: list[str]) -> int:
    out = Path(argv[1])
    out.mkdir(parents=True, exist_ok=True)
    configure()
    import stet.domain.document_generator as generator
    from stet.domain.model import PassageEntry, WordEntry

    oracle = obj(json.loads(gzip.open(FIXTURE, "rt", encoding="utf-8").read()))
    made = 0
    for name, raw in obj(oracle["docs"]).items():
        rec = obj(raw)
        clock = dt.datetime.fromisoformat(text(rec["clock"]))

        class Fixed(dt.datetime):
            @classmethod
            def now(cls, tz: dt.tzinfo | None = None) -> Fixed:  # type: ignore[override]
                return cls(clock.year, clock.month, clock.day, clock.hour, clock.minute, clock.second)

        generator.datetime = Fixed  # type: ignore[attr-defined,misc]
        entries: list[WordEntry] = []
        for e_raw in items(rec["word_entries"]):
            e = obj(e_raw)
            passages: list[PassageEntry] = []
            for p_raw in items(e["passage_entries"]):
                p = obj(p_raw)
                bolding = p["source_text_with_bolding"]
                passages.append(
                    PassageEntry(
                        source_reference=text(p["source_reference"]),
                        source_text=text(p["source_text"]),
                        target_reference=text(p["target_reference"]),
                        target_text=text(p["target_text"]),
                        source_text_with_bolding=None if bolding is None else text(bolding),
                        occurrence_index=number(p["occurrence_index"]),
                        occurrence_total=number(p["occurrence_total"]),
                    )
                )
            entries.append(
                WordEntry(
                    words=[text(w) for w in items(e["words"])],
                    strongs_numbers=text(e["strongs_numbers"]),
                    definition=text(e["definition"]),
                    passage_entries=passages,
                    bolded_phrases=[text(w) for w in items(e["bolded_phrases"])],
                )
            )
        req = obj(rec["request"])
        generator.generate_docx(entries, str(out / f"{name}.docx"), text(req["lang0_code"]), text(req["lang1_code"]), bool(req["use_increased_line_spacing"]))
        made += 1
    print(f"{made} documents written to {out}")
    return 0 if made == EXPECTED else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
