"""The oracle of `doc-wordread`: what python-docx (the library the Python STET and Passages apps read their Word files with) makes of the bundled files.

    python ci/wordread_oracle.py OUT_DIR [--stet DIR] [--rg DIR]

Writes `OUT_DIR/<file name>.json` for each of the 13 STET word lists (`SourceTable`) and the 5 Reviewer's Guide files (`RgParagraphs`):

  SourceTable  {"tables": [{"rows": [{"cells": [cell text, ...], "definition": [{"text": ..., "style": style name or null}, ...]}]}]}
               every table of the body (`doc.tables`), every row, `row.cells` text, and the paragraphs of the SECOND cell with their paragraph style names
               (`paragraph.style.name`): what `stet/domain/parser.py` reads
  RgParagraphs {"paragraphs": [text, ...]}   the body-level paragraphs only (`doc.paragraphs`: not the ones inside a content control such as the table
               of contents, not the ones in tables): what `passages/reviewers_guide/parser.py` reads

The Rust reader must produce the same JSON (the test `crates/doc-wordread/tests/oracle.rs` compares them). CI only: Python is used here as the reference and
nowhere else. python-docx 1.2.0 is the version DOC pins (`backend/requirements.txt`). mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

from docx import Document

JsonValue = None | bool | int | float | str | list["JsonValue"] | dict[str, "JsonValue"]


def source_table(path: Path) -> JsonValue:
    doc = Document(str(path))
    tables: list[JsonValue] = []
    for table in doc.tables:
        rows: list[JsonValue] = []
        for row in table.rows:
            cells = row.cells
            definition: list[JsonValue] = []
            if len(cells) > 1:
                for paragraph in cells[1].paragraphs:
                    style = paragraph.style
                    definition.append({"text": paragraph.text, "style": style.name if style is not None else None})
            rows.append({"cells": [cell.text for cell in cells], "definition": definition})
        tables.append({"rows": rows})
    return {"tables": tables}


def rg_paragraphs(path: Path) -> JsonValue:
    doc = Document(str(path))
    return {"paragraphs": [p.text for p in doc.paragraphs]}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("out", type=Path)
    ap.add_argument("--stet", type=Path, default=Path("../backend/stet/data"))
    ap.add_argument("--rg", type=Path, default=Path("../backend/passages/data/en_rg"))
    a = ap.parse_args()
    out: Path = a.out
    out.mkdir(parents=True, exist_ok=True)
    count = 0
    for path in sorted(a.stet.glob("*.docx")):
        (out / f"{path.name}.json").write_text(json.dumps(source_table(path), ensure_ascii=False), encoding="utf-8")
        count += 1
    for path in sorted(a.rg.glob("*.docx")):
        (out / f"{path.name}.json").write_text(json.dumps(rg_paragraphs(path), ensure_ascii=False), encoding="utf-8")
        count += 1
    print(f"wordread oracle: {count} files written to {out}")
    return 0 if count else 1


if __name__ == "__main__":
    raise SystemExit(main())
