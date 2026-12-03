"""Tests of `ci/docx_compare.py`: a tiny job built with the Python generator, a "served" docx in a different zip container, and the part-by-part comparison.
mypy --strict clean, no typing.Any."""

from __future__ import annotations

import io
import json
import sys
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "ci"))
sys.path.insert(0, str(HERE.parent / "docx"))
sys.path.insert(0, str(HERE))
import docx_compare  # noqa: E402
import docx_fixture  # noqa: E402
import gen_docx  # noqa: E402

BOOK, TITLE1, TITLE2, YEAR = "Luke", "Cebuano: Translation Notes for Luke", "English: Translation Notes for Luke", 2026


def tiny_job() -> list[dict[str, object]]:
    return [docx_fixture.part('<h1 class="resource-title">Translation Notes</h1>\n<p>Hello <a href="https://example.org/">link</a>.</p>')]


def write_job(out: Path, key: str, parts: list[dict[str, object]]) -> list[tuple[str, bytes]]:
    """The job file the worker dumps, and the Python package's parts (the served docx is written by the caller)."""
    (out / f"{key}.docx-job.json").write_text(json.dumps({"book_name": BOOK, "title1": TITLE1, "title2": TITLE2, "year": YEAR, "parts": parts}), encoding="utf-8")
    data, _warnings = gen_docx.build(parts, BOOK, TITLE1, TITLE2, YEAR)
    return docx_compare.package_parts(data)


def write_package(path: Path, parts: list[tuple[str, bytes]], compression: int = zipfile.ZIP_STORED) -> None:
    """A docx with these parts in this order; STORED by default so the container bytes differ from the generator's deflated zip."""
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", compression) as z:
        for name, data in parts:
            z.writestr(name, data)
    path.write_bytes(buf.getvalue())


def test_the_same_parts_in_another_container_pass(tmp_path: Path) -> None:
    parts = write_job(tmp_path, "k1", tiny_job())
    write_package(tmp_path / "k1.docx", parts)
    assert docx_compare.compare_dir(tmp_path) == [("k1", None)]
    assert docx_compare.main([str(tmp_path), "--min", "1"]) == 0


def test_a_changed_byte_in_one_part_fails(tmp_path: Path) -> None:
    parts = write_job(tmp_path, "k1", tiny_job())
    i = next(n for n, (name, _) in enumerate(parts) if name == "word/document.xml")
    data = bytearray(parts[i][1])
    data[len(data) // 2] ^= 0x01
    parts[i] = (parts[i][0], bytes(data))
    write_package(tmp_path / "k1.docx", parts)
    [(key, problem)] = docx_compare.compare_dir(tmp_path)
    assert key == "k1" and problem is not None and "word/document.xml" in problem
    assert docx_compare.main([str(tmp_path)]) == 1


def test_a_different_part_order_fails(tmp_path: Path) -> None:
    parts = write_job(tmp_path, "k1", tiny_job())
    write_package(tmp_path / "k1.docx", [parts[1], parts[0], *parts[2:]])
    [(_, problem)] = docx_compare.compare_dir(tmp_path)
    assert problem is not None and "order" in problem
    assert docx_compare.main([str(tmp_path)]) == 1


def test_a_missing_part_a_missing_docx_and_too_few_jobs_fail(tmp_path: Path) -> None:
    parts = write_job(tmp_path, "k1", tiny_job())
    write_package(tmp_path / "k1.docx", parts[:-1])
    [(_, problem)] = docx_compare.compare_dir(tmp_path)
    assert problem is not None and "names differ" in problem
    (tmp_path / "k1.docx").unlink()
    [(_, problem)] = docx_compare.compare_dir(tmp_path)
    assert problem is not None and "missing" in problem
    write_package(tmp_path / "k1.docx", parts)
    assert docx_compare.main([str(tmp_path), "--min", "1"]) == 0
    assert docx_compare.main([str(tmp_path), "--min", "2"]) == 1  # one job found, two wanted


def test_a_note_title_flush_left_is_the_named_allowance_and_only_that(tmp_path: Path) -> None:
    """Round 12 `flush-left-headings`: the Rust writer adds a direct left indent of 0 to the title of a note; Python's has none. Any other indent still fails."""
    job = [docx_fixture.part('<h1 class="resource-title">Translation Notes</h1>\n<h2 class="tn-verse-ref">Luke 1:1</h2>\n<h4 class="tn-note">Note</h4>\n<p class="indented">Text.</p>')]
    parts = write_job(tmp_path, "k1", job)
    i = next(n for n, (name, _) in enumerate(parts) if name == "word/document.xml")
    marked = b'<w:pStyle w:val="Heading4"/>'
    assert marked in parts[i][1]
    flush = list(parts)
    flush[i] = (parts[i][0], parts[i][1].replace(marked, marked + b'<w:ind w:left="0"/>'))
    write_package(tmp_path / "k1.docx", flush)
    assert docx_compare.compare_dir(tmp_path) == [("k1", None)]
    other = list(parts)
    other[i] = (parts[i][0], parts[i][1].replace(marked, marked + b'<w:ind w:left="100"/>'))
    write_package(tmp_path / "k1.docx", other)
    [(_, problem)] = docx_compare.compare_dir(tmp_path)
    assert problem is not None
