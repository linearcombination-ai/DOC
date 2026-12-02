"""The docx items on real content (items 2, 8, 9, 10): ceb + en, Luke, every resource type each language offers, against a running stack.

    python ci/docx_real.py --api http://localhost:5005 --files http://localhost:8089 --out DIR --old-src DIR_WITH_THE_OLD_GENERATOR

What it does:
  1. asks the API what resource types ceb and en offer for Luke, requests one docx with all of them (the captain's case for item 9);
  2. runs `docx_check` on the new docx (title page styles, no blank page, running headers, hyperlinks);
  3. reads the job the worker dumped for that docx (`<key>.docx-job.json`, written beside the served `<key>.docx` when DOC_JOBD_DUMP_PARTS is set: the
     writer's exact inputs), runs the generator of the commit before these changes (`--old-src`: an older copy of python/docx, CI only) over the SAME
     parts, and checks the old docx the same way: that is the reproduction, same content, old code against new. (The byte comparison of the new docx with the
     CURRENT Python generator is `ci/docx_compare.py`, a separate step of the job.);
  4. renders both docx with LibreOffice (when available) and reads the pages: where each Heading 1 falls, what the old header would show on each page
     under Word's STYLEREF rule (`docx_pages.word_styleref`), what the new header shows, and which pages name a resource before its first page in that
     language (`docx_pages.early_reports`);
  5. compares the hyperlinks of the docx with the links of the HTML the PDF is made from.
Exit 1 when the new docx fails an XML check, or the new header names a resource early in the XML model. The LibreOffice page report is evidence,
not a gate (LibreOffice is not Word). mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import docx_check  # noqa: E402
import docx_pages  # noqa: E402

JsonValue = None | bool | int | float | str | list["JsonValue"] | dict[str, "JsonValue"]


def http(url: str, body: dict[str, JsonValue] | None = None, timeout: int = 120) -> bytes:
    data = json.dumps(body).encode("utf-8") if body is not None else None
    req = urllib.request.Request(url, data=data, headers={"content-type": "application/json"} if data else {})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        payload: bytes = r.read()
        return payload


def get_json(url: str) -> JsonValue:
    parsed: JsonValue = json.loads(http(url))
    return parsed


def resource_types(api: str, lang: str, book: str) -> list[str]:
    raw = get_json(f"{api}/resource_types/{lang}/{book}")
    out: list[str] = []
    if isinstance(raw, list):
        for item in raw:
            if isinstance(item, list) and item and isinstance(item[0], str):
                out.append(item[0])
    return out


def book_name_in_list(api: str, lang: str, book: str) -> str:
    """The name the book list of the language (the one the wizard shows) gives the book: `/book_codes_for_lang/<lang>` answers `[[code, name], ...]`."""
    raw = get_json(f"{api}/book_codes_for_lang/{lang}")
    if isinstance(raw, list):
        for item in raw:
            if isinstance(item, list) and len(item) >= 2 and item[0] == book and isinstance(item[1], str):
                return item[1]
    return ""


def request_docx(api: str, files: str, body: dict[str, JsonValue], suffixes: tuple[str, ...], out: Path, stem: str, timeout_s: int = 1500, path: str = "/documents_docx") -> str:
    answer = json.loads(http(f"{api}{path}", body))
    task = str(answer["task_id"])
    deadline = time.time() + timeout_s
    while time.time() < deadline:
        status = json.loads(http(f"{api}/task_status/{task}"))
        if status.get("state") == "SUCCESS":
            key = str(status["result"])
            for suffix in suffixes:
                (out / f"{stem}.{suffix}").write_bytes(http(f"{files}/{key}.{suffix}", timeout=300))
            return key
        if status.get("state") == "FAILURE":
            raise SystemExit(f"the request failed: {status}")
        time.sleep(2)
    raise SystemExit(f"no SUCCESS within {timeout_s} s")


def dumped_job(files: str, key: str, out: Path) -> Path:
    """The writer's inputs for this docx, dumped by the worker (DOC_JOBD_DUMP_PARTS) and served next to it by the gateway."""
    try:
        data = http(f"{files}/{key}.docx-job.json", timeout=300)
    except urllib.error.URLError as e:
        raise SystemExit(f"the worker dumped no docx job for {key} (is DOC_JOBD_DUMP_PARTS set on the worker?): {e}")
    path = out / "job.json"
    path.write_bytes(data)
    return path


def generate_old(old_src: Path, job: Path, out: Path) -> Path:
    spec = json.loads(job.read_text(encoding="utf-8"))
    parts_file = out / "parts.json"
    parts_file.write_text(json.dumps(spec["parts"]), encoding="utf-8")
    target = out / "old.docx"
    subprocess.run(
        [sys.executable, "-I", str(old_src / "gen_docx.py"), str(parts_file), str(target), "--book", str(spec["book_name"]), "--title1", str(spec["title1"]), "--title2", str(spec["title2"])],
        check=True,
        capture_output=True,
    )
    return target


def render_pages(docx: Path, out: Path) -> list[list[str]] | None:
    """LibreOffice to PDF, then the text of each page as a list of lines (the first is the page's header line). None when it cannot."""
    soffice = shutil.which("soffice") or shutil.which("libreoffice")
    if soffice is None or shutil.which("pdftotext") is None:
        return None
    env = {**os.environ, "HOME": str(out)}
    run = subprocess.run([soffice, "--headless", "--convert-to", "pdf", "--outdir", str(out), str(docx)], capture_output=True, timeout=1200, env=env, check=False)
    pdf = out / (docx.stem + ".pdf")
    if run.returncode != 0 or not pdf.exists():
        return None
    text = subprocess.run(["pdftotext", "-layout", str(pdf), "-"], capture_output=True, check=True).stdout.decode("utf-8", errors="replace")
    pages = [[ln for ln in page.splitlines() if ln.strip()] for page in text.split("\f")]
    return [p for p in pages if p] or None


def h1_titles(doc: docx_check.Docx) -> list[str]:
    return [docx_check.text_of(p).strip() for p in doc.paragraphs() if doc.style_of(p) == "Heading1"]


def html_links(html: str) -> tuple[set[str], set[str]]:
    ids = set(re.findall(r"""\sid=["']([^"']+)["']""", html))
    internal = {m for m in re.findall(r"""<a [^>]*href=["']#([^"']+)["']""", html) if m in ids}
    external = set(re.findall(r"""<a [^>]*href=["'](https?://[^"']+)["']""", html))
    return internal, external


def docx_links(doc: docx_check.Docx) -> tuple[int, set[str]]:
    anchors = {h.get(f"{docx_check.W}anchor", "") for h in doc.body().iter(f"{docx_check.W}hyperlink") if h.get(f"{docx_check.W}anchor")}
    external = {doc.rels[h.get(f"{docx_check.R}id", "")][1] for h in doc.body().iter(f"{docx_check.W}hyperlink") if h.get(f"{docx_check.R}id")}
    return len(anchors), external


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--api", default="http://localhost:5005")
    ap.add_argument("--files", default="http://localhost:8089")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--old-src", type=Path, required=True)
    ap.add_argument("--book", default="luk")
    ap.add_argument("--langs", default="ceb,en")
    a = ap.parse_args()
    out: Path = a.out
    out.mkdir(parents=True, exist_ok=True)
    lines: list[str] = []

    def say(text: str) -> None:
        print(text, flush=True)
        lines.append(text)

    requests: list[JsonValue] = []
    for lang in a.langs.split(","):
        types = resource_types(a.api, lang, a.book)
        say(f"{lang}: resource types for {a.book}: {types}")
        requests += [{"lang_code": lang, "resource_type": t, "book_code": a.book} for t in types]
    body: dict[str, JsonValue] = {
        "email_address": None, "assembly_strategy_kind": "lbo", "assembly_layout_kind": "1c",
        "generate_pdf": False, "generate_epub": False, "generate_docx": True, "resource_requests": requests,
    }
    key = request_docx(a.api, a.files, body, ("docx",), out, "new")
    html_body = {**body, "generate_docx": False}
    request_docx(a.api, a.files, html_body, ("html",), out, "new", path="/documents")  # the HTML the PDF is made from, for the link comparison
    say(f"document key {key}: new.docx {(out / 'new.docx').stat().st_size} bytes, new.html {(out / 'new.html').stat().st_size} bytes")
    job = dumped_job(a.files, key, out)
    old = generate_old(a.old_src, job, out)
    say(f"old.docx written by the generator of {a.old_src} from the same parts ({old.stat().st_size} bytes)")

    spec = json.loads(job.read_text(encoding="utf-8"))
    joined = "\n".join(str(x.get("content", "")) for x in spec["parts"] if isinstance(x, dict))
    say(f"parts the writer received: {len(spec['parts'])}; <a> with an internal href: {len(re.findall(r'<a [^>]*href=.#', joined))}, with an external href: {len(re.findall(r'<a [^>]*href=.https?://', joined))}, elements with an id: {len(re.findall(r' id=.', joined))}")
    new_doc, old_doc = docx_check.Docx.open(out / "new.docx"), docx_check.Docx.open(old)
    new_res, old_res = docx_check.run_all(out / "new.docx"), docx_check.run_all(old)
    expected_books = {n for n in (book_name_in_list(a.api, lang, a.book) for lang in a.langs.split(",")) if n}
    shown_books = docx_check.header_books(new_doc)
    book_problems = docx_check.header_books_problems(new_doc, expected_books)
    say(f"running header, left: shows {shown_books}; the book lists of {a.langs} name the book {sorted(expected_books)}: {'PASS' if not book_problems else 'FAIL ' + '; '.join(book_problems)}")
    say("")
    say("| check | old generator (same parts) | new generator |")
    say("|---|---|---|")
    for name in docx_check.CHECKS:
        say(f"| {name} | {'PASS' if not old_res[name] else 'FAIL: ' + old_res[name][0][:90]} | {'PASS' if not new_res[name] else 'FAIL: ' + new_res[name][0][:90]} |")

    internal, external = html_links(( out / "new.html").read_text(encoding="utf-8", errors="replace"))
    n_internal, ext = docx_links(new_doc)
    say("")
    say(f"links: the HTML the PDF is made from has {len(internal)} internal link targets that exist and {len(external)} external links; "
        f"the new docx has {n_internal} internal hyperlink targets and {len(ext - docx_check_licence())} external ones; "
        f"external links missing from the docx: {sorted(external - ext)[:5]}")
    old_internal, old_ext = docx_links(old_doc)
    say(f"the old docx has {old_internal} internal and {len(old_ext - docx_check_licence())} external hyperlinks (the licence page's two aside)")

    titles = h1_titles(new_doc)
    say("")
    say(f"Heading 1 titles in the document: {len(titles)} ({', '.join(dict.fromkeys(titles))})")
    pages_old, pages_new = render_pages(old, out), render_pages(out / "new.docx", out)
    report: dict[str, object] = {"checks_new": new_res, "checks_old": old_res, "header_books": {"shown": shown_books, "expected": sorted(expected_books), "problems": book_problems}}
    if pages_old is None or pages_new is None:
        say("LibreOffice or pdftotext unavailable: no page report")
    else:
        labels = [label for _, label in new_doc.heading_labels()]  # the resource each title's header names (a book-name title: the resource after it)
        old_pages_of_titles = docx_pages.locate_titles(titles, pages_old)
        shown_old = docx_pages.word_styleref(titles, old_pages_of_titles, len(pages_old))
        names = {"tn": "Translation Notes", "tq": "Translation Questions", "tw": "Translation Words", "ulb": "Unlocked Literal Bible", "bc": "Bible Commentary", "tn-condensed": "Condensed Translation Notes"}
        per_lang = {lang: {names[t] for t in resource_types(a.api, lang, a.book) if t in names} for lang in a.langs.split(",")}
        first_lang, second_lang = a.langs.split(",")[0], a.langs.split(",")[1]
        langs = docx_pages.split_languages(titles, per_lang[first_lang] - per_lang[second_lang])
        early_old = docx_pages.early_reports(shown_old, titles, old_pages_of_titles, langs)
        shown_new = docx_pages.word_section_header(titles, old_pages_of_titles, pages_old, labels)
        early_new = docx_pages.early_reports(shown_new, labels, old_pages_of_titles, langs)
        say(f"old docx: {len(pages_old)} pages in LibreOffice; under Word's STYLEREF rule {len(early_old)} pages name a resource before its first page in that language")
        for p, name, at in early_old[:12]:
            say(f"  page {p + 1}: header shows {name!r}, its first page in that language is {at + 1 if at >= 0 else 'none'}")
        say(f"new docx (section headers, Word's rule modelled over the same pages): {len(early_new)} pages name a resource before its first page")
        for p, name, at in early_new[:12]:
            say(f"  page {p + 1}: header shows {name!r}, its first page in that language is {at + 1 if at >= 0 else 'none'}")
        say("(LibreOffice does not switch headers at a continuous section break; its rendering of the new docx shows the first header on every page, see new-header-lines.txt)")
        report["early_old"] = len(early_old)
        report["early_new_model"] = len(early_new)
        (out / "old-header-lines.txt").write_text("\n".join(f"{i + 1}: {p[0]}" for i, p in enumerate(pages_old)), encoding="utf-8")
        (out / "new-header-lines.txt").write_text("\n".join(f"{i + 1}: {p[0]}" for i, p in enumerate(pages_new)), encoding="utf-8")
    (out / "summary.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    (out / "report.json").write_text(json.dumps(report, indent=1), encoding="utf-8")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as f:
            f.write("\n".join(lines) + "\n")
    return 1 if any(new_res.values()) or book_problems else 0


def docx_check_licence() -> set[str]:
    return {"http://creativecommons.org/licenses/by-sa/4.0/", "https://BibleInEveryLanguage.org"}


if __name__ == "__main__":
    raise SystemExit(main())
