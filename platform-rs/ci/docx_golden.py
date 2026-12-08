"""Write (or with --check, verify) the golden files the Rust `doc-docx` crate is tested against: what the Python generator (`python/docx/gen_docx.py`) makes
from each fixture job in crates/doc-docx/tests/fixtures/*.json (`{book, title1, title2, parts:[{content}]}`), as a .docx with a fixed time stamp and the
generator's own warnings, plus the character-reference goldens (`html.unescape` of a corpus of tricky strings). The Rust tests compare their parts byte for byte.
A zip's own bytes depend on the zlib that made it, so --check compares the parts, not the archive.
mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import html
import io
import json
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / "python" / "docx")]

import gen_docx  # noqa: E402

CRATE = ROOT / "crates" / "doc-docx" / "tests"
FIXTURES = CRATE / "fixtures"
GOLDEN = CRATE / "golden"

UNESCAPE_CORPUS: list[str] = [
    "plain",
    "&amp; &lt; &gt; &quot; &apos; &nbsp;",
    "&amp &lt &gt &quot &copy &reg &nbsp &Aacute &aacute",
    "&notit; &notin; &not &noti &ampx &amp;x &ltx",
    "&#65; &#x41; &#X41; &#0065; &#65 &#x41 &#;",
    "&#0; &#1; &#8; &#11; &#13; &#14; &#127; &#128; &#129; &#159; &#160;",
    "&#xD800; &#xDFFF; &#x110000; &#x10FFFF; &#xFFFE; &#xFDD0; &#99999999999999999999;",
    "&; &#; &#x; &# & && &&amp; a&b c&d;",
    "&AMP; &Amp; &LT; &GT; &QUOT; &COPY; &REG;",
    "&eacute;&Eacute;&egrave;&Egrave",
    "&NotEqualTilde; &fjlig; &ThickSpace; &bne; &nvlt;",
    "&unknownentity; &x&y&z; &" + "a" * 40 + ";",
    "&" + "a" * 32 + "; &" + "b" * 33 + ";",
    "Ñandú &mdash; “q” &hellip; 日本語 &#x1F600; &#128512;",
    "tab\there &amp;\nnewline &lt;\rcr",
]


def fixed_zip(data: bytes) -> bytes:
    """The same parts in the same order, with a fixed time stamp (so the golden does not change when it is regenerated)."""
    out = io.BytesIO()
    with zipfile.ZipFile(io.BytesIO(data)) as zin, zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zout:
        for info in zin.infolist():
            item = zipfile.ZipInfo(info.filename, date_time=(1980, 1, 1, 0, 0, 0))
            item.compress_type = zipfile.ZIP_DEFLATED
            zout.writestr(item, zin.read(info.filename))
    return out.getvalue()


def parts_of(data: bytes) -> list[tuple[str, bytes]]:
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        return [(i.filename, z.read(i.filename)) for i in z.infolist()]


def build(path: Path) -> tuple[bytes, list[str]]:
    job = json.loads(path.read_text(encoding="utf-8"))
    parts: list[dict[str, object]] = job["parts"]
    generated_on = job.get("generated_on")  # the footer's "Generated on ..." line as printed (a fixture may carry one)
    data, warnings = gen_docx.build(parts, job["book"], job["title1"], job["title2"], int(job["year"]), generated_on if isinstance(generated_on, str) else None)
    return fixed_zip(data), sorted(set(warnings))


def main(argv: list[str]) -> int:
    check = "--check" in argv
    bad: list[str] = []
    GOLDEN.mkdir(parents=True, exist_ok=True)
    wanted: set[str] = set()
    for fixture in sorted(FIXTURES.glob("*.json")):
        data, warnings = build(fixture)
        docx_path = GOLDEN / f"{fixture.stem}.docx"
        warn_path = GOLDEN / f"{fixture.stem}.warnings.json"
        wanted |= {docx_path.name, warn_path.name}
        warn_text = json.dumps(warnings, ensure_ascii=False, indent=1) + "\n"
        if check:
            if not docx_path.exists() or parts_of(docx_path.read_bytes()) != parts_of(data):
                bad.append(f"{docx_path.relative_to(ROOT)}: its parts differ from what the Python makes")
            if not warn_path.exists() or warn_path.read_text(encoding="utf-8") != warn_text:
                bad.append(f"{warn_path.relative_to(ROOT)} differs from what the Python reports")
        else:
            docx_path.write_bytes(data)
            warn_path.write_text(warn_text, encoding="utf-8")
    unescape_path = GOLDEN / "unescape.json"
    wanted.add(unescape_path.name)
    unescape_text = json.dumps([[s, html.unescape(s)] for s in UNESCAPE_CORPUS], ensure_ascii=False, indent=1) + "\n"
    if check:
        if not unescape_path.exists() or unescape_path.read_text(encoding="utf-8") != unescape_text:
            bad.append(f"{unescape_path.relative_to(ROOT)} differs from html.unescape")
        bad.extend(f"{GOLDEN.relative_to(ROOT)}/{p.name} is not produced by this script" for p in sorted(GOLDEN.glob("*")) if p.name not in wanted)
    else:
        unescape_path.write_text(unescape_text, encoding="utf-8")
    for line in bad:
        print(line)
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
