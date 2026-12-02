"""Write fixtures/stet-passages/stet_oracle.json.gz and the two crafted STET source files: what DOC's own Python left for STET in the core experiment
(task doc-rust-core-stet-passages: `corpus/oracle/{f1,f2,stet}`, `corpus/books/*.json`, `corpus/sources/stet_crafted`), reduced to what `crates/doc-stet/tests` compares with.

* `f1`: for each of the 13 bundled source files, `get_word_entry_dtos(lang, "en"-or-the-experiment's-target)`: the parsed entries (1,324 in all) and the
  accumulated `(code, name)` pairs, with the book lists the parser was given (`book_codes_for_lang_from_usfm_only`);
* `f2`: the 204 reference cases of `_parse_ref_to_dto` and `extract_chapter_and_beyond` (the grammar, with its quirks);
* `docs`: the 11 documents (7 pairs of the real files, 4 crafted sources): request, key, the `WordEntry[]` that `generate_docx` was given (`job.word_entries`), the
  book lists and resource types of the run, and which typed books it read (language, book, resource type, the national name DOC read for it);
* the verse text itself is not here: `verse_oracle.json.gz` holds the verse maps of the same typed books (`ci/gen_verse_oracle.py`).

Nothing is computed here: the Python oracle's data is copied, so the file is evidence of what DOC does, defects included. Usage: gen_stet_oracle.py <corpus dir containing
books/, oracle/ and sources/>. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import gzip
import json
import shutil
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parents[1] / "fixtures" / "stet-passages"

Json = dict[str, object]


def load(path: Path) -> Json:
    raw: object = json.loads(path.read_text(encoding="utf-8"))
    assert isinstance(raw, dict)
    return {str(k): v for k, v in raw.items()}


def obj(value: object) -> Json:
    assert isinstance(value, dict)
    return {str(k): v for k, v in value.items()}


def items(value: object) -> list[object]:
    assert isinstance(value, list)
    return list(value)


def main(argv: list[str]) -> int:
    corpus = Path(argv[1])
    blobs: dict[str, Json] = {}
    for path in sorted((corpus / "books").glob("*.json")):
        blobs[path.stem] = load(path)
    f1: dict[str, Json] = {}
    for path in sorted((corpus / "oracle" / "f1").glob("*.json")):
        d = load(path)
        f1[str(d["lang0"])] = {"lang0": d["lang0"], "lang1": d["lang1"], "book_lists": d["book_lists"], "dtos": d["dtos"], "lang0_book_codes_and_names": d["lang0_book_codes_and_names"]}
    f2 = load(corpus / "oracle" / "f2.json")
    docs: dict[str, Json] = {}
    for path in sorted((corpus / "oracle" / "stet").glob("*.json")):
        d = load(path)
        req = obj(d["request"])
        lang0, lang1 = str(req["lang0_code"]), str(req["lang1_code"])
        name = str(d["name"])
        books: list[Json] = []
        for side in ("lang0", "lang1"):
            for ref in items(obj(d["usfm"])[side]):
                blob = blobs[str(obj(ref)["blob"])]
                books.append({"side": side, "lang": blob["lang_code"], "book": blob["book_code"], "resource_type": blob["resource_type_name"], "national_book_name": blob["national_book_name"]})
        job = obj(d["job"])
        doc: Json = {
            "request": req,
            "key": d["key"],
            "clock": d["clock"],
            "crafted": name.startswith("f4_"),
            "note": d["note"],
            "book_lists": d["book_lists"],
            "resource_types": d["resource_types"],
            "lang0_book_codes_and_names": d["lang0_book_codes_and_names"],
            "word_entries": job["word_entries"],
            "books": books,
        }
        # the parsed entries are the same as f1's when the pair is f1's (the 13 files with the experiment's targets): keep them only when they are not
        same = not name.startswith("f4_") and lang0 in f1 and f1[lang0]["lang1"] == lang1
        if same:
            assert f1[lang0]["dtos"] == d["dtos"], name
            doc["dtos_in_f1"] = lang0
        else:
            doc["dtos"] = d["dtos"]
        docs[name] = doc
    out: Json = {"source": "data/doc-rust-core-stet-passages/prototype/corpus.tar.gz (oracle/f1, oracle/f2.json, oracle/stet/*.json, books/*.json)", "f1": f1, "f2": f2, "docs": docs}
    OUT.mkdir(parents=True, exist_ok=True)
    text = json.dumps(out, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
    with gzip.GzipFile(OUT / "stet_oracle.json.gz", "wb", mtime=0) as gz:
        gz.write(text.encode("utf-8"))
    crafted = OUT / "stet_crafted"
    crafted.mkdir(parents=True, exist_ok=True)
    for src in sorted((corpus / "sources" / "stet_crafted").glob("*.docx")):
        shutil.copyfile(src, crafted / src.name)
    entries = sum(len(items(obj(v)["dtos"])) for v in f1.values())
    passages = sum(len(items(obj(w)["passage_entries"])) for v in docs.values() if not v["crafted"] for w in items(v["word_entries"]))
    print(f"f1: {len(f1)} files, {entries} entries; f2: {len(items(f2['cases']))} cases; docs: {len(docs)} ({passages} passages in the 7 real pairs)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
