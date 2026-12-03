"""CI-only diagnosis helper: what the abu 1 Thessalonians chapter 1 looks like at verse 10 in DOC's working files (the USFM Python split, the sidecar's HTML) and in the
Rust worker's clone of the book. Prints the lines of each file around verse 10; the person reading the output decides which reader is right.

    python ci/abu_diag.py DIR      (DIR holds py-abu_*_1th_1.usfm / .html and rs-*.usfm, copied out of the containers by the workflow)

Standard library only; mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path


def show_usfm(name: str, text: str) -> None:
    lines = text.splitlines()
    chapter_one = next((i for i, line in enumerate(lines) if re.match(r"\\c\s+1\s*$", line.strip())), 0)
    print(f"=== {name}: {len(lines)} lines, chapter 1 starts at line {chapter_one + 1}")
    hits = [i for i in range(chapter_one, len(lines)) if re.match(r"\\v\s+10\b", lines[i].strip())]
    if not hits:
        print("  no line starting `\\v 10` after `\\c 1`")
        wide = [i for i in range(len(lines)) if re.search(r"\\v\s+1[0-9]?\b", lines[i])][:12]
        for i in wide:
            print(f"  {i + 1}: {lines[i][:160]!r}")
        return
    for i in hits:
        print(f"  \\v 10 at line {i + 1} (a second hit means a duplicate verse 10):")
        for j in range(max(0, i - 3), min(len(lines), i + 7)):
            print(f"    {j + 1}: {lines[j][:200]!r}")


def show_html(name: str, text: str) -> None:
    print(f"=== {name}: {len(text)} characters")
    print("  verse markers (sup.versemarker):", re.findall(r'<sup[^>]*class="versemarker"[^>]*>([^<]*)</sup>', text))
    print("  the last 700 characters:")
    print("    " + text[-700:].replace("\n", "\n    "))
    for m in re.finditer(r'<span[^>]*class="verse"[^>]*>\s*10\s*</span>|<span[^>]*class="verse"[^>]*>[^<]*\b10\b[^<]*</span>', text):
        start = max(0, m.start() - 200)
        print(f"  verse 10 marker at {m.start()}:")
        print("    " + text[start : m.end() + 600].replace("\n", "\n    "))
    if not re.search(r'class="verse"[^>]*>[^<]*10', text):
        print("  no verse-10 span in the HTML; the verse spans found:")
        print("   ", re.findall(r'<span[^>]*class="verse"[^>]*>([^<]*)</span>', text))


def main(directory: str) -> int:
    root = Path(directory)
    files = sorted(root.glob("*"))
    if not files:
        print(f"no files in {root}: the chapter was not found in the containers")
        return 0
    for f in files:
        text = f.read_text(encoding="utf-8", errors="replace")
        if f.suffix == ".html":
            show_html(f.name, text)
        elif f.suffix == ".usfm":
            show_usfm(f.name, text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
