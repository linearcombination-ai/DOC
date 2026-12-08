"""Pass table of DOC's own end-to-end tests (tests/e2e/doc) on the Rust stack against DOC's FastAPI baseline, from junit XML files.

    python ci/e2e_table.py --rs <dir with junit files> --doc <dir with junit files> [--out table.md]

Each directory holds one or more junit XML files (the CI runs three groups per stack; a directory is searched recursively for `*.xml`). The output is
markdown: one row per test file (passed / failed / skipped on each stack), then every test whose outcome differs, with the first line of the
failure message, then the failures both stacks share. A test the Rust stack skips under the named allowance `usfm-repair-off` (DOC does not repair
USFM, see e2e/usfm_repair_off.py) and DOC's stack passes is listed apart, with its count, and is not counted as a difference. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import re
import sys
import xml.etree.ElementTree as ET
from dataclasses import dataclass
from pathlib import Path


ALLOWANCE = "usfm-repair-off"


@dataclass(frozen=True)
class Outcome:
    status: str  # passed | failed | skipped
    detail: str


def module_of(classname: str) -> str:
    """`tests.e2e.doc.test_api.TestX` or `tests.e2e.doc.test_api` -> `test_api.py`; a Playwright class name containing `doc_test_3.ts` -> `doc_test_3.ts`."""
    playwright = re.search(r"[A-Za-z_]+_test(?:_\d+)?\.ts", classname)
    if playwright:
        return playwright.group(0)
    parts = classname.split(".")
    for i, part in enumerate(parts):
        if part.startswith("test_"):
            return f"{part}.py"
        if i == len(parts) - 1:
            return f"{part}.py"
    return classname


def first_line(text: str) -> str:
    for line in text.strip().splitlines():
        if line.strip():
            return line.strip()[:200]
    return ""


def load(directory: Path) -> dict[str, Outcome]:
    out: dict[str, Outcome] = {}
    for path in sorted(directory.rglob("*.xml")):
        try:
            root = ET.parse(path).getroot()
        except ET.ParseError:
            continue
        for case in root.iter("testcase"):
            classname = case.get("classname", "")
            if classname:
                name = f"{module_of(classname)}::{case.get('name', '')}"
            else:
                # pytest reports a module that is skipped as a whole with an empty class name and the dotted module path as the name; each group reports it once
                module = f"{(case.get('name', '') or 'unnamed').split('.')[-1]}.py"
                name = f"{module}::(module skipped as a whole)"
                n = 1
                while name in out:
                    n += 1
                    name = f"{module}::(module skipped as a whole) #{n}"
            failure = case.find("failure")
            error = case.find("error")
            skipped = case.find("skipped")
            if failure is not None:
                out[name] = Outcome("failed", first_line(failure.get("message", "") or (failure.text or "")))
            elif error is not None:
                out[name] = Outcome("failed", first_line(error.get("message", "") or (error.text or "")))
            elif skipped is not None:
                out[name] = Outcome("skipped", first_line(skipped.get("message", "")))
            else:
                out[name] = Outcome("passed", "")
    return out


def counts(results: dict[str, Outcome], module: str) -> tuple[int, int, int]:
    rows = [o for n, o in results.items() if n.startswith(module + "::")]
    return (sum(o.status == "passed" for o in rows), sum(o.status == "failed" for o in rows), sum(o.status == "skipped" for o in rows))


def cell(o: Outcome | None) -> str:
    return o.detail.replace("|", "/") if o else ""


def render(rs: dict[str, Outcome], doc: dict[str, Outcome]) -> str:
    modules = sorted({n.split("::")[0] for n in [*rs, *doc]})
    lines = [
        "| test file | tests | RS pass | RS fail | RS skip | DOC pass | DOC fail | DOC skip |",
        "|---|---:|---:|---:|---:|---:|---:|---:|",
    ]
    totals = [0, 0, 0, 0, 0, 0, 0]
    for m in modules:
        tp, tf, tsk = counts(rs, m)
        dp, df, dsk = counts(doc, m)
        total = max(tp + tf + tsk, dp + df + dsk)
        lines.append(f"| {m} | {total} | {tp} | {tf} | {tsk} | {dp} | {df} | {dsk} |")
        for i, v in enumerate([total, tp, tf, tsk, dp, df, dsk]):
            totals[i] += v
    lines.append("| **total** | " + " | ".join(f"**{t}**" for t in totals) + " |")
    differ_all = [(n, rs.get(n), doc.get(n)) for n in sorted({*rs, *doc}) if (rs.get(n) or Outcome("absent", "")).status != (doc.get(n) or Outcome("absent", "")).status]
    allowed = [d for d in differ_all if d[1] is not None and d[1].status == "skipped" and ALLOWANCE in d[1].detail and d[2] is not None and d[2].status == "passed"]
    differ = [d for d in differ_all if d not in allowed]
    lines += ["", f"### Outcome differs between the stacks ({len(differ)})", "", "| test | RS | DOC | RS detail | DOC detail |", "|---|---|---|---|---|"]
    for name, a, b in differ:
        lines.append(f"| {name} | {a.status if a else 'absent'} | {b.status if b else 'absent'} | {cell(a)} | {cell(b)} |")
    lines += ["", f"### Named allowance `{ALLOWANCE}` ({len(allowed)})", ""]
    lines += ["DOC does not repair USFM; the Rust stack skips these documents (no verses without the repair), DOC's stack passes them. Not counted as a difference above.", ""]
    lines += [f"* `{n}`" for n, _, _ in allowed]
    both = [(n, rs[n]) for n in sorted(rs) if rs[n].status == "failed" and n in doc and doc[n].status == "failed"]
    lines += ["", f"### Fail on both stacks ({len(both)})", ""]
    lines += [f"* `{n}`: {o.detail}" for n, o in both]
    return "\n".join(lines) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--rs", type=Path, required=True)
    parser.add_argument("--doc", type=Path, required=True)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    text = render(load(args.rs), load(args.doc))
    if args.out:
        args.out.write_text(text, encoding="utf-8")
    sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
