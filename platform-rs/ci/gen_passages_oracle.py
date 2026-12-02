"""Write fixtures/stet-passages/passages_oracle.json.gz and rg_oracle.json.gz: what DOC's own Python produced for Passages in the core experiment
(task doc-rust-core-stet-passages: `corpus/oracle/passages/*.json`, `corpus/oracle/f5.json`, `f6.json`, `f6_pure.json`), reduced to what the Rust `doc-passages`
tests compare with. Nothing is computed here: the Python oracle's data is copied, so the files are evidence of what DOC does, defects included.

* `passages_oracle.json.gz`: the 18 requests (the NT survey in en + es-419 and 17 crafted ones): request, the resource types the language offered, the typed
  books it read (language and book code; their verse maps are in `verse_oracle.json.gz`), the cache key, the exception DOC raised or the `Passage[]` it built
  for each language, and per table row what the document dump showed (`cantSplit`, `pageBreakBefore` on the first paragraph, the length of every paragraph).
* `rg_oracle.json.gz`: the Reviewer's Guide parser (the 270 references of the five bundled guides and 20 edge strings, the lists, the endpoint output) and the
  exhaustive verse list parser (86 blocks, 9,022 lines, 12 edge strings, the two localised lists).

Usage: gen_passages_oracle.py <corpus dir containing oracle/>. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import gzip
import json
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parents[1] / "fixtures" / "stet-passages"

Json = dict[str, object]


def as_obj(value: object) -> Json:
    assert isinstance(value, dict), type(value)
    return {str(k): v for k, v in value.items()}


def as_list(value: object) -> list[object]:
    assert isinstance(value, list), type(value)
    return list(value)


def load(path: Path) -> Json:
    return as_obj(json.loads(path.read_text(encoding="utf-8")))


def write_gz(name: str, payload: Json) -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    text = json.dumps(payload, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
    with gzip.GzipFile(OUT / name, "wb", mtime=0) as gz:
        gz.write(text.encode("utf-8"))
    return len(text)


def request_record(rec: Json) -> Json:
    out: Json = {"name": rec["name"], "note": rec.get("note", ""), "key": rec["key"], "request": rec["request"], "clock": rec["clock"]}
    types: Json = {}
    for lang, entry in as_obj(rec["resource_types"]).items():
        types[lang] = [str(as_list(t)[0]) for t in as_list(as_obj(entry)["types"])]
    out["resource_types"] = types
    out["usfm"] = [{"lang_code": str(as_obj(b)["lang_code"]), "book_code": str(as_obj(b)["book_code"])} for b in as_list(rec["usfm"])]
    error = rec.get("error")
    if isinstance(error, str):
        out["error"] = error.split(":", 1)[0]
    job = rec.get("job")
    if isinstance(job, dict) and "lang0_passages" in job:
        out["lang0_passages"] = as_obj(job)["lang0_passages"]
        out["lang1_passages"] = as_obj(job)["lang1_passages"]
    rows: list[object] = []
    for row in as_list(rec.get("rows", [])):
        r = as_obj(row)
        cells = [[{"len": as_obj(p)["len"], "page_break_before": as_obj(p)["pageBreakBefore"]} for p in as_list(cell)] for cell in as_list(r["cells"])]
        rows.append({"cant_split": r["cantSplit"], "cells": cells})
    out["rows"] = rows
    return out


def main(argv: list[str]) -> int:
    corpus = Path(argv[1])
    requests = [request_record(load(p)) for p in sorted((corpus / "oracle" / "passages").glob("*.json"))]
    n = write_gz("passages_oracle.json.gz", {"source": "data/doc-rust-core-stet-passages/prototype/corpus.tar.gz (oracle/passages/*.json)", "requests": requests})
    print(f"passages_oracle: {len(requests)} requests, {n} bytes of JSON")
    f5, f6, f6_pure = load(corpus / "oracle" / "f5.json"), load(corpus / "oracle" / "f6.json"), load(corpus / "oracle" / "f6_pure.json")
    f5_files: list[object] = []
    for f in as_list(f5["files"]):
        o = as_obj(f)
        f5_files.append({"survey": o["survey"], "refs": o["refs"], "parsed": o["parsed"]})
    n = write_gz(
        "rg_oracle.json.gz",
        {
            "source": "data/doc-rust-core-stet-passages/prototype/corpus.tar.gz (oracle/f5.json, f6.json, f6_pure.json)",
            "f5": {"files": f5_files, "edges": f5["edges"], "localized": f5["localized"]},
            "f6_pure": {"blocks": f6_pure["blocks"], "lines": f6_pure["lines"], "edges": f6_pure["edges"]},
            "f6": {"lists": f6["lists"]},
        },
    )
    print(f"rg_oracle: {n} bytes of JSON")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
