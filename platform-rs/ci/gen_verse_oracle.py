"""Write fixtures/stet-passages/verse_oracle.json.gz and pins.json: the verse maps DOC's own Python left on the typed books of the core experiment's
corpus (task doc-rust-core-stet-passages: `corpus/books/*.json`, `corpus/pins.json`), reduced to what the Rust `doc-verse` corpus test compares with.

Per typed book: which pinned repository it was read from (key in pins.json), its language, book code and resource type, and for each chapter the verse map as
`split_into_verses` left it (label, the verse's `<span class="verse">` HTML). Nothing is computed here: the Python oracle's data is copied, so the file is
evidence of what DOC does, defects included. Usage: gen_verse_oracle.py <corpus dir containing books/ and pins.json>.
mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import gzip
import json
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parents[1] / "fixtures" / "stet-passages"

Json = dict[str, object]


def repo_key(pins: dict[str, Json], lang: str, book: str) -> str:
    for key in sorted(pins):
        if key.startswith(f"{lang}_{book}_"):  # a per-book Writer repository
            return key
    whole = [k for k in sorted(pins) if k.startswith(f"{lang}_") and k.count("_") == 1]  # a whole-Bible repository (`en_ulb`, `fr_f10`)
    if len(whole) == 1:
        return whole[0]
    raise SystemExit(f"no pinned repository for {lang} {book}")


def main(argv: list[str]) -> int:
    corpus = Path(argv[1])
    pins_raw: object = json.loads((corpus / "pins.json").read_text(encoding="utf-8"))
    assert isinstance(pins_raw, dict)
    pins: dict[str, Json] = {str(k): v for k, v in pins_raw.items() if isinstance(v, dict)}
    books: list[Json] = []
    per_book_chapters: list[dict[str, list[list[str]]]] = []
    for path in sorted((corpus / "books").glob("*.json")):
        raw: object = json.loads(path.read_text(encoding="utf-8"))
        assert isinstance(raw, dict)
        lang, book = str(raw["lang_code"]), str(raw["book_code"])
        chapters: dict[str, list[list[str]]] = {}
        raw_chapters = raw["chapters"]
        assert isinstance(raw_chapters, list)
        for entry in raw_chapters:
            assert isinstance(entry, list) and len(entry) == 2
            number, body = entry
            assert isinstance(body, dict)
            verses = body["verses"]
            assert isinstance(verses, list)
            chapters[str(number)] = [[str(v[0]), str(v[1])] for v in verses]
        per_book_chapters.append(chapters)
        books.append({"repo": repo_key(pins, lang, book), "lang": lang, "book": book, "resource_type": str(raw["resource_type_name"]), "chapters": chapters})
    OUT.mkdir(parents=True, exist_ok=True)
    text = json.dumps({"source": "data/doc-rust-core-stet-passages/prototype/corpus.tar.gz (books/*.json, post clean_chapter_html + split_into_verses)", "books": books}, ensure_ascii=False, separators=(",", ":"))
    with gzip.GzipFile(OUT / "verse_oracle.json.gz", "wb", mtime=0) as gz:
        gz.write(text.encode("utf-8"))
    (OUT / "pins.json").write_text(json.dumps(pins, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    print(f"{len(books)} typed books, {sum(len(chapters) for chapters in per_book_chapters)} chapters")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
