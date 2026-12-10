"""A survey of the Translation Words repositories of every language the catalogue has, without building a document.

    python ci/tw_survey.py --out DIR [--catalog-json FILE | --languages-json FILE] [--from-dir DIR] [--workers 4] [--also pt-br,fr,ru,hi] [--max-languages N]

Why: es-419's Translation Words has articles with a space and brackets in the file name (`groan (3).md`); the entry id is `{lang}-{file stem}`, the id was cut at the space, the quote never closed
and the Word writer lost 625 of 1,059 entries (data/doc-rs-tw-wrong-link-target/report.md). The always-on docx job checks three languages. This reads the file names and the titles of every language's
repository, which is cheap (one shallow clone each, no document is built), so any other language with odd articles is found now and not by a reader.

Where the languages come from: the catalogue DOC uses (the data API, `Primary` content rows, the query of `crates/doc-catalog`, resource type `tw`); with `--catalog-json` a saved answer of it; when
the API refuses the request, the languages that have content (`crates/doc-l10n/tests/fixtures/gateway_flags/primary_content_languages.json`, committed) with the repository name `{lang}_tw` under
`https://content.bibletranslationtools.org/WA-Catalog/` (the pattern every row of the catalogue has). `--from-dir DIR` reads `DIR/{lang}/` (a clone, or the files) instead of cloning (the tests, and a rerun).

What is checked, for each language, on the articles the platform reads (`bible/kt/*.md`, `bible/names/*.md`, `bible/other/*.md`, as `doc-md` reads them):
  * the entry id (`doc_interleave::tw::entry_id` of the entry's name, `doc_interleave::tw::entry_slugs`): every character that is not a letter, a digit, `-`, `_` or `.` becomes `-` (the stems that needed it),
    and when two folders have a file of one stem (hi and ru: `kt/forsaken.md` and `other/forsaken.md`) the file of the first folder (`kt`, `names`, `other`) keeps the stem and the other is named `folder-stem`
    (information: the entries told apart). A FAIL is two entries that still have one id after that rule (a link would go to the other word's entry); the rule is written here as the Rust writes it, and
    `crates/doc-interleave/tests/fixtures/entry_slugs.json` is run by both, so they cannot differ;
  * the title (`doc_md::links::localized_translation_word`: the first line, after `# `, up to the first comma): an article with no title (the platform skips it), titles with `&`, `<`, `>` or `"` (the
    renderer writes them as character references: the heading is found by the escaped text) and with markdown marks (`*`, `_`, a backtick, `[`, `]`, `\\`, `~`: the heading may not read as the word), and
    two articles with one title (the list links the first), and an article with a later heading (`# ` or `### `) that begins with the title (information: the platform writes the article's id on the first
    heading only, so the id is on the document once and the later heading has none; before that rule it was written on every one, as the Python's `str.replace` does, and a second bookmark was lost in Word);
  * the file names: a space, a bracket, a quote, another symbol, a name that is not UTF-8 text, two stems that differ only in case, and (information only) non-ASCII letters.
Verdict: `FAIL` when two entries still have one id after the rule; `ODD` when anything else above was found except the duplicate titles, the entries told apart by their folder and the later headings (the fix handles each: the id is
made safe, a heading with no id is plain text in the list, the second of two stems is named by its folder, a later heading has no id; two articles with one title are normal, every language has some: the second is not in
the word list, its entry is in the definitions, so they are information only, like the non-ASCII names); `OK`;
`NOT REACHED` when the repository could not be cloned (said so, never counted as OK). Exit 1 on a FAIL, and when no language was reached.

Writes `tw-survey.md` (the table, then what is odd and examples), `tw-survey.json` and `selected-languages.txt`: the languages the full link-class check (`ci/tw_link_check.py`) runs on, which is
the `--odd` most unusual ones (the score: two entries with one id, then stems made safe, then titles with `& < > "` or markdown marks, then articles with no title; the languages the always-on docx
job already checks, `--known`, are left out) and the `--also` ones that were reached. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tempfile
import time
import unicodedata
from collections.abc import Callable, Iterable
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from pathlib import Path

CATALOG_URL = "https://api.bibleineverylanguage.org/v1/graphql"
CONTENT_HOST = "https://content.bibletranslationtools.org/WA-Catalog"
PRIMARY_QUERY = (
    "\nquery MyQuery {\n  git_repo(\n    where: {content: {wa_content_metadata: {status: {_eq: \"Primary\"}}}}\n  ) {\n    repo_url\n    content {\n      resource_type\n      language {\n"
    "        english_name\n        ietf_code\n        national_name\n        direction\n      }\n    }\n  }\n}\n    "
)
ROOT = Path(__file__).resolve().parents[1]
LANGUAGES_WITH_CONTENT = ROOT / "crates" / "doc-l10n" / "tests" / "fixtures" / "gateway_flags" / "primary_content_languages.json"
ARTICLE_DIRS = ("bible/kt", "bible/names", "bible/other")
HTML_SPECIAL = frozenset('&<>"')
MARKDOWN_SPECIAL = frozenset("*_`[]\\~")
MAX_EXAMPLES = 8


def entry_stem_id(stem: str) -> str:
    """`doc_interleave::tw::entry_id` without the language: every character that is not a letter, a digit, `-`, `_` or `.` is `-`."""
    return "".join(c if c.isalnum() or c in "-_." else "-" for c in stem)


def folder_rank(folder: str) -> tuple[int, str]:
    """`doc_interleave::tw::folder_rank`: the order the reader takes the folders (`kt`, `names`, `other`), any other folder after them by its name."""
    return {"kt": (0, ""), "names": (1, ""), "other": (2, "")}.get(folder, (3, folder))


def entry_slugs(paths: Iterable[str]) -> dict[str, str]:
    """`doc_interleave::tw::entry_slugs` by the path of each file (`bible/kt/forsaken.md`): the file stem, and for the entry that has to give way when another has the same id (two folders with one stem, or two stems
    that are one id once `entry_stem_id` has made them safe) `folder-stem`, with `-2`, `-3` after it if that is taken too. The first folder in the order the reader takes them keeps the stem (then by path); the
    qualified names are made after every entry that keeps its stem has it. `crates/doc-interleave/tests/fixtures/entry_slugs.json` is run by this and by the Rust."""

    def folder(path: str) -> str:
        parts = path.split("/")
        return parts[-2] if len(parts) >= 2 else ""

    def stem(path: str) -> str:
        name = path.rsplit("/", 1)[-1]
        i = name.rfind(".")
        return name[:i] if i > 0 else name

    order = sorted(set(paths), key=lambda p: (folder_rank(folder(p)), p))
    taken: set[str] = set()
    slugs: dict[str, str] = {}
    gave_way: list[str] = []
    for path in order:
        if entry_stem_id(stem(path)) in taken:
            gave_way.append(path)
        else:
            taken.add(entry_stem_id(stem(path)))
            slugs[path] = stem(path)
    for path in gave_way:
        base = f"{folder(path)}-{stem(path)}"
        slug, n = base, 2
        while entry_stem_id(slug) in taken:
            slug, n = f"{base}-{n}", n + 1
        taken.add(entry_stem_id(slug))
        slugs[path] = slug
    return slugs


def localized_word(content: str) -> str:
    """`doc_md::links::localized_translation_word` (`tw_utils.py`) on the article as `tw_book` reads it (a title that starts `# "` has the quote dropped first)."""
    if content.startswith('# "'):
        content = "# " + content[3:]
    first_line = content.split("\n")[0]
    comps = first_line.split("# ")
    word = comps[1] if len(comps) >= 2 else ""
    if "," in word:
        word = word.split(",")[0]
    return word.strip()


def heading_lines(content: str) -> list[tuple[int, str]]:
    """`(level, text)` of every heading line that the renderer turns into an `<h3>`, not counting fenced code: a `# ` line (`sub_heading` turns `h1` into `h3`; the first one is the title) and a `### ` line
    (an `h3` stays one)."""
    found: list[tuple[int, str]] = []
    fenced = False
    for line in content.split("\n"):
        if line.lstrip().startswith("```"):
            fenced = not fenced
        elif not fenced and line.startswith("# "):
            found.append((1, line[2:].strip()))
        elif not fenced and line.startswith("### "):
            found.append((3, line[4:].strip()))
    return found


def top_headings(content: str) -> int:
    return sum(1 for level, _ in heading_lines(content) if level == 1)


def html_text(s: str) -> str:
    """A title as the renderer writes it into the heading (`doc_interleave::tw::html_text`)."""
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace('"', "&quot;")


def repeats_of_title(content: str, word: str) -> list[str]:
    """The headings after the title that begin with the title. The platform finds the entry's heading by `<h3>` + the title and writes the id on the first one only (`replacen`, once); the Python-parity compat
    (and the platform before that rule) wrote it on each of them (`str.replace`), so these are the places an id was written twice: information now."""
    lead = html_text(word)
    again: list[str] = []
    titled = False
    for level, text in heading_lines(content):
        if level == 1 and not titled:
            titled = True
        elif lead and html_text(text).startswith(lead):
            again.append(text)
    return again


def odd_name_kind(stem: str) -> list[str]:
    """What is unusual about a file stem, in the words of the table: `space`, `bracket`, `quote`, `symbol` (any other character an id does not keep)."""
    kinds: list[str] = []
    if any(c.isspace() for c in stem):
        kinds.append("space")
    if any(c in "()[]{}" for c in stem):
        kinds.append("bracket")
    if any(c in "'\"`" for c in stem):
        kinds.append("quote")
    if any(not (c.isalnum() or c in "-_." or c.isspace() or c in "()[]{}'\"`") for c in stem):
        kinds.append("symbol")
    return kinds


@dataclass
class LangSurvey:
    lang: str
    repo: str = ""
    status: str = "ok"  # `ok`, `not reached` (the clone failed), `no articles` (cloned, nothing under bible/kt, names, other)
    note: str = ""
    articles: int = 0
    sanitised: list[str] = field(default_factory=list)  # `stem -> id`
    collisions: list[str] = field(default_factory=list)  # `id: file, file`: two entries with one id after the rule (a FAIL)
    told_apart: list[str] = field(default_factory=list)  # `file -> name`: an entry named by its folder because another folder has the stem (information: the rule handles it)
    html_titles: list[str] = field(default_factory=list)
    markdown_titles: list[str] = field(default_factory=list)
    no_title: list[str] = field(default_factory=list)
    duplicate_titles: list[str] = field(default_factory=list)
    odd_names: list[str] = field(default_factory=list)
    case_only: list[str] = field(default_factory=list)
    not_utf8: list[str] = field(default_factory=list)
    extra_headings: list[str] = field(default_factory=list)  # `file (n top-level headings)`: information
    repeated_headings: list[str] = field(default_factory=list)  # `file: heading`: a later heading that begins with the title (information: it has no id, the first heading has it)
    non_ascii_names: int = 0

    def verdict(self) -> str:
        if self.status != "ok":
            return "NOT REACHED" if self.status == "not reached" else "NO ARTICLES"
        if self.collisions:
            return "FAIL"
        odd = (self.sanitised, self.html_titles, self.markdown_titles, self.no_title, self.odd_names, self.case_only, self.not_utf8)
        return "ODD" if any(odd) else "OK"

    def unusual(self) -> int:
        """How unusual the language's articles are, for the choice of the languages the link-class check runs on."""
        return 1000 * len(self.collisions) + 100 * len(self.sanitised) + 10 * (len(self.html_titles) + len(self.markdown_titles) + len(self.case_only) + len(self.not_utf8)) + len(self.no_title)


def article_files(root: Path) -> list[tuple[str, Path]]:
    """`(folder, file)` of every article, as `doc-md` globs them: `bible/kt/*.md`, `bible/names/*.md`, `bible/other/*.md`, each folder's files in name order."""
    found: list[tuple[str, Path]] = []
    for folder in ARTICLE_DIRS:
        d = root / folder
        if d.is_dir():
            found.extend((folder, p) for p in sorted(d.glob("*.md"), key=lambda p: p.name))
    return found


def survey_dir(lang: str, root: Path, repo: str = "", slug_rule: Callable[[Iterable[str]], dict[str, str]] | None = None) -> LangSurvey:
    """The survey of one language's repository directory (no network). `slug_rule` is the rule that names the entries (the Rust's, `entry_slugs`, when none is given); a test passes another to show that two entries with one id fail."""
    s = LangSurvey(lang=lang, repo=repo)
    files = article_files(root)
    if not files:
        s.status = "no articles"
        return s
    s.articles = len(files)
    ids: dict[str, list[str]] = {}
    slugs = (slug_rule or entry_slugs)(f"{folder}/{path.name}" for folder, path in files)
    titles: dict[str, list[str]] = {}
    stems: dict[str, list[str]] = {}
    for folder, path in files:
        stem = path.stem
        label = f"{folder.split('/')[1]}/{path.name}"
        slug = slugs[f"{folder}/{path.name}"]
        entry = entry_stem_id(slug)
        ids.setdefault(entry, []).append(label)
        if slug != stem:
            s.told_apart.append(f"{label} -> {slug}")
        stems.setdefault(stem.casefold(), []).append(stem)
        if entry_stem_id(stem) != stem:
            s.sanitised.append(f"{stem} -> {entry_stem_id(stem)}")
        kinds = odd_name_kind(stem)
        if kinds:
            s.odd_names.append(f"{label} ({', '.join(kinds)})")
        if any(ord(c) > 127 for c in path.name):
            s.non_ascii_names += 1
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            s.not_utf8.append(label)
            continue
        word = localized_word(text)
        if not word:
            s.no_title.append(label)
            continue
        titles.setdefault(word, []).append(label)
        if top_headings(text) > 1:
            s.extra_headings.append(f"{label} ({top_headings(text)} top-level headings)")
        again = repeats_of_title(text, word)
        if again:
            s.repeated_headings.append(f"{label}: {', '.join(again)[:60]}")
        if any(c in HTML_SPECIAL for c in word):
            s.html_titles.append(f"{label}: {word}")
        if any(c in MARKDOWN_SPECIAL for c in word):
            s.markdown_titles.append(f"{label}: {word}")
    s.collisions = [f"{i}: {', '.join(labels)}" for i, labels in sorted(ids.items()) if len(labels) > 1]
    s.duplicate_titles = [f"{w}: {', '.join(labels)}" for w, labels in sorted(titles.items()) if len(labels) > 1]
    s.case_only = [", ".join(sorted(set(v))) for _, v in sorted(stems.items()) if len(set(v)) > 1]
    return s


# ---------------------------------------------------------------------------------------------------------------- the catalogue


def catalog_rows(answer: object) -> list[tuple[str, str]]:
    """`(language code, repository URL)` of every Translation Words row of a catalogue answer (`data.git_repo[]`: `repo_url` and `content.resource_type` and `content.language.ietf_code`)."""
    if not isinstance(answer, dict) or not isinstance(answer.get("data"), dict):
        raise ValueError("the catalogue answer has no `data`")
    rows = answer["data"].get("git_repo")
    if not isinstance(rows, list):
        raise ValueError("the catalogue answer has no `data.git_repo` list")
    out: list[tuple[str, str]] = []
    for row in rows:
        content = row.get("content") if isinstance(row, dict) else None
        language = content.get("language") if isinstance(content, dict) else None
        if not (isinstance(row, dict) and isinstance(content, dict) and isinstance(language, dict)):
            continue
        url, kind, code = row.get("repo_url"), content.get("resource_type"), language.get("ietf_code")
        if kind == "tw" and isinstance(url, str) and isinstance(code, str) and url and code:
            out.append((code, url))
    return sorted(set(out))


def fetch_catalog() -> list[tuple[str, str]]:
    """The live Primary catalogue (curl: the API's front door refuses Python's default client; DOC's two header values come from the environment or are the platform's own defaults)."""
    agent = os.environ.get("USER_AGENT_STR") or "wa-doc"
    xrw = os.environ.get("X_REQUESTED_WITH_VALUE") or "WA-Tool-Doc"
    body = json.dumps({"query": PRIMARY_QUERY})
    done = subprocess.run(
        ["curl", "-sS", "--fail", "-m", "180", "-A", agent, "-H", f"X-Requested-With: {xrw}", "-H", "content-type: application/json", "--data", body, CATALOG_URL],
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode != 0:
        raise OSError(f"curl failed ({done.returncode}): {done.stderr.strip()[:200]}")
    return catalog_rows(json.loads(done.stdout))


def languages_with_content(path: Path = LANGUAGES_WITH_CONTENT) -> list[tuple[str, str]]:
    """The fallback: every language that has content, with the repository name the catalogue's rows have (`{lang}_tw`); a language with no such repository is reported as not reached."""
    raw: object = json.loads(path.read_text(encoding="utf-8"))
    listed = raw.get("languages") if isinstance(raw, dict) else raw
    codes = [c for c in listed if isinstance(c, str)] if isinstance(listed, list) else []
    return sorted({(c, f"{CONTENT_HOST}/{c}_tw") for c in codes})


# ---------------------------------------------------------------------------------------------------------------- cloning


def clone(url: str, dest: Path, attempts: int = 3, timeout_s: int = 300) -> str:
    """One shallow, single-branch clone of `url` into `dest`, tried `attempts` times with a pause; returns "" or what went wrong."""
    last = ""
    for attempt in range(attempts):
        if attempt:
            time.sleep(5 * attempt)
        done = subprocess.run(
            ["git", "-c", "http.lowSpeedLimit=1000", "-c", "http.lowSpeedTime=60", "clone", "--quiet", "--depth", "1", "--single-branch", url, str(dest)],
            capture_output=True,
            text=True,
            timeout=timeout_s,
            check=False,
            env={**os.environ, "GIT_TERMINAL_PROMPT": "0"},
        )
        if done.returncode == 0:
            return ""
        last = done.stderr.strip().splitlines()[-1][:160] if done.stderr.strip() else f"git exited {done.returncode}"
        if "not found" in last.lower() or "does not exist" in last.lower() or "404" in last:
            break  # a repository that is not there is not there on the next try either
    return last


def survey_remote(lang: str, url: str, work: Path) -> LangSurvey:
    dest = work / lang
    try:
        problem = clone(url, dest)
    except (subprocess.TimeoutExpired, OSError) as e:
        problem = f"{type(e).__name__}: {e}"[:160]
    if problem:
        s = LangSurvey(lang=lang, repo=url, status="not reached", note=problem)
        return s
    return survey_dir(lang, dest, url)


# ---------------------------------------------------------------------------------------------------------------- the report


def table(surveys: list[LangSurvey]) -> list[str]:
    lines = [
        "| language | articles | stems made safe | id collisions | same stem in two folders (told apart, info) | titles with `& < > \"` | titles with markdown marks | no title | later heading begins with the title (info) | second `#` heading (info) | duplicate titles (info) | odd file names | other-case twins | not UTF-8 | non-ASCII names (info) | verdict |",
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|",
    ]
    for s in surveys:
        if s.status != "ok":
            lines.append(f"| {s.lang} | - | - | - | - | - | - | - | - | - | - | - | - | - | - | {s.verdict()}{': ' + s.note if s.note else ''} |")
            continue
        lines.append(
            f"| {s.lang} | {s.articles} | {len(s.sanitised)} | {len(s.collisions)} | {len(s.told_apart)} | {len(s.html_titles)} | {len(s.markdown_titles)} | {len(s.no_title)} | {len(s.repeated_headings)} | {len(s.extra_headings)} | {len(s.duplicate_titles)} | "
            f"{len(s.odd_names)} | {len(s.case_only)} | {len(s.not_utf8)} | {s.non_ascii_names} | {s.verdict()} |"
        )
    return lines


def examples(label: str, items: list[str]) -> str:
    shown = "; ".join(items[:MAX_EXAMPLES])
    return f"  * {label} ({len(items)}): {shown}{' ...' if len(items) > MAX_EXAMPLES else ''}"


def details(surveys: list[LangSurvey]) -> list[str]:
    lines: list[str] = []
    for s in surveys:
        if s.verdict() in ("OK",) and not (s.told_apart or s.repeated_headings):
            continue
        lines.append(f"* **{s.lang}** ({s.verdict()}) {s.repo}")
        if s.status != "ok":
            lines.append(f"  * {s.note or s.status}")
            continue
        for label, items in (
            ("stems made safe in the id", s.sanitised),
            ("two entries with one id", s.collisions),
            ("entries named by their folder because another folder has the stem (information: the id is told apart)", s.told_apart),
            ("titles with `& < > \"`", s.html_titles),
            ("titles with markdown marks", s.markdown_titles),
            ("articles with no title (skipped by the platform)", s.no_title),
            ("articles with a later heading that begins with the title (information: only the first heading has the id)", s.repeated_headings),
            ("articles with a second top-level heading (information)", s.extra_headings),
            ("one title on several articles (information: the list links the first, every entry is in the definitions)", s.duplicate_titles),
            ("odd file names", s.odd_names),
            ("stems that differ only in case", s.case_only),
            ("files that are not UTF-8", s.not_utf8),
        ):
            if items:
                lines.append(examples(label, items))
    return lines


def select_for_link_check(surveys: Iterable[LangSurvey], also: list[str], odd: int = 3, known: Iterable[str] = ()) -> list[str]:
    """The languages the full link-class check runs on: the `odd` most unusual ones (FAIL first, then by `LangSurvey.unusual`, ties by code; the languages in `known` are not chosen, the always-on job
    checks them), then the `--also` ones that were reached (in the order given), without repeats."""
    surveys = list(surveys)
    skip = set(known)
    candidates = sorted((s for s in surveys if s.verdict() in ("ODD", "FAIL") and s.lang not in skip), key=lambda s: (-s.unusual(), s.lang))
    chosen: list[str] = [s.lang for s in candidates[: max(0, odd)]]
    reached = {s.lang for s in surveys if s.status == "ok"}
    chosen += [a for a in also if a in reached and a not in chosen]
    return chosen


def render(surveys: list[LangSurvey], source: str, selected: list[str]) -> str:
    counts: dict[str, int] = {}
    for s in surveys:
        counts[s.verdict()] = counts.get(s.verdict(), 0) + 1
    head = [
        "# Translation Words survey",
        "",
        f"{len(surveys)} languages with a Translation Words repository ({source}); " + ", ".join(f"{n} {v}" for v, n in sorted(counts.items())) + ".",
        "No document was built: the file names and the first line of every article of `bible/kt`, `bible/names` and `bible/other` were read.",
        "",
    ]
    odd = [s for s in surveys if s.verdict() not in ("OK",)]
    return "\n".join(
        [*head, *table(surveys), "", "## What is not plain", "", *(details(surveys) or ["nothing: every language is OK"]), "", f"## The full link-class check runs on: {', '.join(selected) or 'none'} (the most unusual ones not checked every day, and the big ones)", "", f"({len(odd)} languages not OK)", ""]
    )


def to_json(surveys: list[LangSurvey], selected: list[str]) -> str:
    return json.dumps(
        {"selected": selected, "languages": [{**s.__dict__, "verdict": s.verdict()} for s in surveys]},
        ensure_ascii=False,
        indent=1,
    ) + "\n"


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").split("\n")[0])
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--catalog-json", type=Path, help="a saved answer of the catalogue (the Primary query) instead of asking the API")
    ap.add_argument("--languages-json", type=Path, help="the list of languages with content (default: the committed one) when the API cannot be asked")
    ap.add_argument("--from-dir", type=Path, help="read DIR/<language>/ instead of cloning")
    ap.add_argument("--workers", type=int, default=4, help="clones at a time (default 4: this is somebody else's server)")
    ap.add_argument("--also", default="pt-br,fr,ru,hi", help="languages to run the full link-class check on besides the odd ones, when reached")
    ap.add_argument("--odd", type=int, default=3, help="how many of the most unusual languages the link-class check runs on (default 3)")
    ap.add_argument("--known", default="en,ceb,es-419", help="the languages the always-on docx job already checks (not chosen as odd)")
    ap.add_argument("--max-languages", type=int, default=0, help="survey only the first N languages (0: all)")
    ap.add_argument("--languages", default="", help="survey only these languages (comma list)")
    a = ap.parse_args(argv)
    out: Path = a.out
    out.mkdir(parents=True, exist_ok=True)

    source = "the catalogue, `Primary` rows with resource type `tw`"
    if a.from_dir is not None and a.catalog_json is None:
        rows = sorted((p.name, f"{CONTENT_HOST}/{p.name}_tw") for p in a.from_dir.iterdir() if p.is_dir())
        source = f"the directories of {a.from_dir}"
    elif a.catalog_json is not None:
        rows = catalog_rows(json.loads(a.catalog_json.read_text(encoding="utf-8")))
        source = f"a saved answer of the catalogue ({a.catalog_json.name})"
    else:
        try:
            rows = fetch_catalog()
        except (OSError, ValueError) as e:
            print(f"the catalogue cannot be asked ({e}); falling back to the languages that have content, repository `<lang>_tw`", flush=True)
            rows = languages_with_content(a.languages_json or LANGUAGES_WITH_CONTENT)
            source = "the list of languages with content, repositories named `<lang>_tw` (the catalogue could not be asked)"
    if a.languages:
        wanted = {x for x in a.languages.split(",") if x}
        rows = [r for r in rows if r[0] in wanted]
    if a.max_languages:
        rows = rows[: a.max_languages]
    print(f"{len(rows)} Translation Words repositories", flush=True)

    with tempfile.TemporaryDirectory(prefix="tw-survey-") as tmp:
        work = Path(tmp)

        def one(row: tuple[str, str]) -> LangSurvey:
            lang, url = row
            s = survey_dir(lang, a.from_dir / lang, url) if a.from_dir is not None else survey_remote(lang, url, work)
            print(f"  {lang}: {s.verdict()} ({s.articles} articles)", flush=True)
            if a.from_dir is None:
                subprocess.run(["rm", "-rf", str(work / lang)], check=False)  # the clone is not kept: the survey is its report
            return s

        with ThreadPoolExecutor(max_workers=max(1, a.workers)) as pool:
            surveys = list(pool.map(one, rows))
    surveys.sort(key=lambda s: unicodedata.normalize("NFKD", s.lang))
    selected = select_for_link_check(surveys, [x for x in a.also.split(",") if x], a.odd, [x for x in a.known.split(",") if x])
    text = render(surveys, source, selected)
    (out / "tw-survey.md").write_text(text, encoding="utf-8")
    (out / "tw-survey.json").write_text(to_json(surveys, selected), encoding="utf-8")
    (out / "selected-languages.txt").write_text(",".join(selected), encoding="utf-8")
    print(text)
    reached = [s for s in surveys if s.status == "ok"]
    if not reached:
        print("FAIL: no repository was reached")
        return 1
    failing = [s.lang for s in surveys if s.verdict() == "FAIL"]
    if failing:
        print(f"FAIL: two entries with one id in {', '.join(failing)}")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
