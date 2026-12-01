"""CI-only oracle: the docx the Rust writer made, against the one the Python generator makes from the same inputs.

    python ci/docx_compare.py OUTPUT_DIR [--min N]

The worker, started with DOC_JOBD_DUMP_PARTS=1, writes beside every served `<key>.docx` a `<key>.docx-job.json` holding exactly the writer's inputs:
{"book_name", "title1", "title2", "year", "parts"}. This script reads every `*.docx-job.json` in OUTPUT_DIR, runs `python/docx/gen_docx.build(parts, book_name,
title1, title2, year)` and compares the Python package with `<key>.docx` PART BY PART: the same part names in the same order, every part byte-equal. The zip
containers are never compared (they differ). One line per key, then a summary. Exit 1 on any difference, on a missing or unreadable `<key>.docx`, or when fewer
than --min jobs were found. Standard library only (the generator is imported from python/docx). mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import io
import json
import sys
import zipfile
from pathlib import Path

GENERATOR_DIR = Path(__file__).resolve().parent.parent / "python" / "docx"

JsonValue = None | bool | int | float | str | list["JsonValue"] | dict[str, "JsonValue"]


def package_parts(data: bytes) -> list[tuple[str, bytes]]:
    """The parts of a docx package, in the order of the archive."""
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        return [(i.filename, z.read(i.filename)) for i in z.infolist()]


def first_difference(python: list[tuple[str, bytes]], served: list[tuple[str, bytes]]) -> str | None:
    """None when both packages hold the same parts in the same order, byte for byte; else a one-line reason."""
    names_py, names_rs = [n for n, _ in python], [n for n, _ in served]
    if names_py != names_rs:
        only_py = [n for n in names_py if n not in names_rs]
        only_rs = [n for n in names_rs if n not in names_py]
        if only_py or only_rs:
            return f"part names differ: only in python {only_py}, only in served {only_rs}"
        return f"part order differs: python {names_py[:6]}..., served {names_rs[:6]}..."
    for (name, a), (_, b) in zip(python, served):
        if a != b:
            at = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
            return f"part {name} differs at byte {at} (python {len(a)} bytes, served {len(b)} bytes)"
    return None


def load_job(path: Path) -> tuple[list[dict[str, object]], str, str, str, int]:
    raw: JsonValue = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(raw, dict):
        raise ValueError("the job file is not an object")
    parts_raw = raw.get("parts")
    if not isinstance(parts_raw, list) or not all(isinstance(p, dict) for p in parts_raw):
        raise ValueError("`parts` is not a list of objects")
    parts: list[dict[str, object]] = [dict(p) for p in parts_raw if isinstance(p, dict)]
    year = raw.get("year")
    if isinstance(year, bool) or not isinstance(year, int):
        raise ValueError("`year` is not an integer")
    texts: list[str] = []
    for key in ("book_name", "title1", "title2"):
        value = raw.get(key)
        if not isinstance(value, str):
            raise ValueError(f"`{key}` is not a string")
        texts.append(value)
    return parts, texts[0], texts[1], texts[2], year


def compare_dir(out_dir: Path) -> list[tuple[str, str | None]]:
    """One (key, problem) per `*.docx-job.json`; the problem is None when the served docx equals the Python one part by part."""
    sys.path.insert(0, str(GENERATOR_DIR))
    import gen_docx  # the Python generator, the oracle

    results: list[tuple[str, str | None]] = []
    for job in sorted(out_dir.glob("*.docx-job.json")):
        key = job.name[: -len(".docx-job.json")]
        served = out_dir / f"{key}.docx"
        if not served.is_file():
            results.append((key, f"{served.name} is missing next to its job file"))
            continue
        try:
            parts, book, title1, title2, year = load_job(job)
            python_pkg, _warnings = gen_docx.build(parts, book, title1, title2, year)
            problem = first_difference(package_parts(python_pkg), package_parts(served.read_bytes()))
        except (ValueError, OSError, zipfile.BadZipFile, KeyError) as e:
            problem = f"cannot compare: {e}"
        results.append((key, problem))
    return results


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0] if __doc__ else None)
    ap.add_argument("output_dir", type=Path)
    ap.add_argument("--min", type=int, default=1, dest="minimum", help="fail when fewer jobs than this were found (default 1)")
    a = ap.parse_args(argv)
    results = compare_dir(a.output_dir)
    for key, problem in results:
        print(f"{'SAME' if problem is None else 'DIFF'} {key}" + ("" if problem is None else f": {problem}"))
    different = [k for k, p in results if p is not None]
    print(f"docx_compare: {len(results)} jobs, {len(results) - len(different)} identical part by part, {len(different)} different (minimum {a.minimum})")
    if len(results) < a.minimum:
        print(f"FAIL: fewer than {a.minimum} docx jobs were found in {a.output_dir} (is DOC_JOBD_DUMP_PARTS set on the worker?)")
        return 1
    return 1 if different else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
