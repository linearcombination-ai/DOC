"""CI-only oracle: the docx the Rust writer made, against the one the Python generator makes from the same inputs.

    python ci/docx_compare.py OUTPUT_DIR [--min N]

The worker, started with DOC_JOBD_DUMP_PARTS=1, writes beside every served `<key>.docx` a `<key>.docx-job.json` holding exactly the writer's inputs:
{"book_name", "title1", "title2", "year", "parts"}. This script reads every `*.docx-job.json` in OUTPUT_DIR, runs `python/docx/gen_docx.build(parts, book_name,
title1, title2, year)` and compares the Python package with `<key>.docx` PART BY PART: the same part names in the same order, every part byte-equal. A served package with a font table (text of a script the Latin face lacks, stage 8) is also compared with its script markup removed (`without_script_fonts`) and with the flush-left note titles and questions of round 12 normalised (`without_flush_headings`); the zip
containers are never compared (they differ). One line per key, then a summary. Exit 1 on any difference, on a missing or unreadable `<key>.docx`, or when fewer
than --min jobs were found. Standard library only (the generator is imported from python/docx). mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import io
import json
import re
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


RPR = re.compile(r"<w:rPr>(.*?)</w:rPr>", re.S)
SCRIPT_TAGS = re.compile(r"<w:(?:rFonts|rtl|cs|lang)(?: [^>]*)?/>")
MERGE = re.compile(r'(<w:r>(?:<w:rPr>(?:(?!</w:rPr>).)*</w:rPr>)?)<w:t xml:space="preserve">([^<]*)</w:t></w:r>\1<w:t xml:space="preserve">', re.S)
SCRIPT_RUN = re.compile(r'<w:r><w:rPr>(?:(?!</w:rPr>).)*?<w:rFonts [^>]*w:cs="([^"]*)"[^>]*/>(?:(?!</w:rPr>).)*</w:rPr><w:t[^>]*>([^<]*)</w:t>', re.S)


def _strip_rpr(m: re.Match[str]) -> str:
    inner = SCRIPT_TAGS.sub("", m.group(1))
    return f"<w:rPr>{inner}</w:rPr>" if inner else ""


def _merge_runs(xml: str) -> str:
    previous = None
    while previous != xml:
        previous = xml
        xml = MERGE.sub(lambda m: f'{m.group(1)}<w:t xml:space="preserve">{m.group(2)}', xml)
    return xml


def without_script_fonts(parts: list[tuple[str, bytes]]) -> tuple[list[tuple[str, bytes]], list[str]]:
    """The package as the Python generator would write it, when the Rust writer's script-font mechanism (stage 8: text of a script the Latin face lacks names a face Word has
    for it) is the only addition: no `word/fontTable.xml`, no `w:rFonts`/`w:rtl`/`w:cs`/`w:lang` inside the run properties of the body and the headers, the runs
    split at script boundaries joined again. Returns the parts and a line per script run found (face and text), to say which text was given a face."""
    found: list[str] = []
    out: list[tuple[str, bytes]] = []
    for name, data in parts:
        if name == "word/fontTable.xml":
            continue
        run_part = name == "word/document.xml" or (name.startswith("word/header") and name.endswith(".xml"))
        if run_part:
            text = data.decode("utf-8")
            found += [f"{face}: {t[:40]}" for face, t in SCRIPT_RUN.findall(text)]
            text = _merge_runs(RPR.sub(_strip_rpr, text))
            data = text.encode("utf-8")
        elif name == "[Content_Types].xml":
            data = re.sub(rb'<Override PartName="/word/fontTable.xml"[^>]*/>', b"", data)
        elif name == "word/_rels/document.xml.rels":
            data = re.sub(rb'<Relationship [^>]*fontTable[^>]*/>', b"", data)
        out.append((name, data))
    return out, found


FLUSH_HEADING = b'<w:pStyle w:val="Heading4"/><w:ind w:left="0"/>'


def without_flush_headings(parts: list[tuple[str, bytes]]) -> tuple[list[tuple[str, bytes]], int]:
    """The named allowance `flush-left-headings` (round 12): the title of a translation note and a Bible Commentary question carry a direct `w:ind w:left="0"`, so they
    start at the left margin in line with the verse reference; the Python generator leaves them at the style's 0.2 inch. The package without it, and how many were removed."""
    count = 0
    out: list[tuple[str, bytes]] = []
    for name, data in parts:
        if name == "word/document.xml":
            count += data.count(FLUSH_HEADING)
            data = data.replace(FLUSH_HEADING, b'<w:pStyle w:val="Heading4"/>')
        out.append((name, data))
    return out, count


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
            py_parts, rs_parts = package_parts(python_pkg), package_parts(served.read_bytes())
            problem = first_difference(py_parts, rs_parts)
            if problem is not None:
                plain, flushed = without_flush_headings(rs_parts)
                print(f"  flush-left headings in {key}: {flushed}")
                py_cmp = py_parts
                if any(n == "word/fontTable.xml" for n, _ in plain):
                    plain, found = without_script_fonts(plain)
                    py_cmp = [(n, _merge_runs(d.decode("utf-8")).encode("utf-8") if n == "word/document.xml" else d) for n, d in py_parts]
                    for line in found[:12]:
                        print(f"  script run in {key}: {line}")
                    print(f"  script runs in {key}: {len(found)}")
                again = first_difference(py_cmp, plain)
                print(f"  {key} with the allowances applied: {'identical' if again is None else again}")
                problem = None if again is None else f"{problem}; and with the allowances applied: {again}"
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
