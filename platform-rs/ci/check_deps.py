"""Fail when the crate dependencies break the seams of the STET and Passages conversion (docs/STET-PASSAGES-SEAMS.md, section 3).

Reads every `crates/*/Cargo.toml` (normal and build dependencies; `[dev-dependencies]` are test support and not part of a crate's shape) and checks the
*transitive* closure over the workspace crates against the rules below. A crate that does not exist yet (doc-passages, doc-stet, the `-svc` crates, doc-wordread,
doc-wordtable) is not an error: its rules apply the day it is added, which is the point.

    python ci/check_deps.py            check the repository (exit 1 on a violation)
    python ci/check_deps.py --self-test  prove the rules fire on synthetic manifests (exit 1 if a rule does not)

No third-party packages; mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import sys
import tomllib
from pathlib import Path

CRATES = Path(__file__).resolve().parents[1] / "crates"

# the two apps' logic crates and their service crates
APPS = ("doc-passages", "doc-stet")
SVC = ("doc-passages-svc", "doc-stet-svc")
# the Passages job handler (stage 2): a shell crate (worker I/O) that is not the HTTP service of stage 4
HANDLERS = ("doc-passages-handler", "doc-stet-handler")
# crates that only the new code may use; DOC's own path must never depend on them
NEW = ("doc-verse", "doc-wordread", "doc-wordtable", "doc-passages", "doc-stet", "doc-passages-svc", "doc-stet-svc", "doc-passages-handler", "doc-stet-handler")
# DOC's own path
DOC_OWN = ("doc-app", "doc-shell", "doc-interleave", "doc-md", "doc-request", "doc-lookup", "doc-ports", "doc-model", "doc-contract", "doc-canon", "doc-docx", "doc-look")
# shells: processes, routes, workers
SHELLS = ("doc-shell", "doc-app", "doc-jobd", "doc-jobs", "doc-e2e", *SVC, *HANDLERS)
# what the apps' logic crates (and the verse layer) must not reach for: DOC's interleaver, markdown engine, kitchen adapter and docx writer
NOT_FOR_APPS = ("doc-interleave", "doc-md", "doc-canon", "doc-docx")
# what a logic crate of an app may depend on (everything else in the workspace is refused)
APP_ALLOWED = ("doc-books", "doc-l10n", "doc-model", "doc-contract", "doc-request", "doc-lookup", "doc-ports", "doc-usfm", "doc-verse", "doc-wordread", "doc-look")
# doc-l10n (the catalog of the document words, docs/L10N.md) has no workspace dependency and sits below every crate that writes a word into a document.
# the table-document writer (docs/WORDTABLE-HELPERS.md): the container and escaping of doc-docx and the look (styles table, page) of doc-look, nothing else of the
# workspace. The apps do not
# depend on it either (doc-wordtable reaches doc-docx, which the apps may not): the shell crates map a job to a document and call it.
WORDTABLE = "doc-wordtable"
WORDTABLE_ALLOWED = ("doc-docx", "doc-look", "doc-l10n")
# the 66 books (code, English name, chapters, number) read from kitchen's `canon`: the one place the core, DOC's own path and the apps share kitchen's data. It
# is a leaf: it names no other crate of the workspace (so no adapter, no interleaver, no shell, no app can come in through it), and nothing of kitchen but `canon`.
BOOKS_CRATE = "doc-books"
# the numbering schemes of the Bible's verses (versification) read from kitchen's `canon`: the one place that names kitchen's versification types (its own scheme id, the
# mapping of a verse, the pairing of two schemes, the sniff of a Bible, the table of declared schemes). It is shared (DOC's own path may use it, for verse interleaving later; the
# apps reach it through doc-verse and the shells through doc-jobs), so it sits below the shells, the apps and DOC's interleaver, and it needs nothing but the book table, the
# USFM model it reads verses from and what that model needs.
SCHEME_CRATE = "doc-scheme"
SCHEME_ALLOWED = ("doc-books", "doc-usfm", "doc-model", "doc-l10n")
# the crates that name kitchen's `canon` directly (the others reach it through one of these)
CANON_DIRECT = ("doc-books", "doc-canon", "doc-kitchen", "doc-scheme")
# the lower crates of the new code: no shell, no DOC interleaver, no app
LOWER = ("doc-usfm", "doc-verse", "doc-wordread", "doc-scheme")

Graph = dict[str, set[str]]


def parse_manifest(text: str) -> tuple[str, set[str]]:
    data = tomllib.loads(text)
    pkg = data.get("package")
    name = str(pkg["name"]) if isinstance(pkg, dict) and "name" in pkg else ""
    deps: set[str] = set()
    for table in ("dependencies", "build-dependencies"):
        section = data.get(table)
        if isinstance(section, dict):
            deps.update(str(k) for k in section)
    return name, deps


def read_graph(crates_dir: Path) -> Graph:
    graph: Graph = {}
    for manifest in sorted(crates_dir.glob("*/Cargo.toml")):
        name, deps = parse_manifest(manifest.read_text(encoding="utf-8"))
        if name:
            graph[name] = deps
    return graph


def closure(graph: Graph, root: str) -> set[str]:
    seen: set[str] = set()
    todo = [root]
    while todo:
        for dep in graph.get(todo.pop(), set()):
            if dep in graph and dep not in seen:
                seen.add(dep)
                todo.append(dep)
    return seen


def violations(graph: Graph) -> list[str]:
    out: list[str] = []

    def need_none(crate: str, forbidden: tuple[str, ...], why: str) -> None:
        if crate not in graph:
            return
        reach = closure(graph, crate)
        for f in forbidden:
            if f in reach and f != crate:
                out.append(f"{crate} depends (transitively) on {f}: {why}")

    for app in APPS:
        other = tuple(a for a in APPS if a != app)
        need_none(app, other, "doc-passages and doc-stet must not depend on each other")
        need_none(app, SHELLS, "an app's logic crate must not depend on a shell crate")
        need_none(app, NOT_FOR_APPS, "the apps use none of DOC's interleaver, markdown engine, kitchen adapter or docx writer")
        if app in graph:
            direct = graph[app]
            for d in sorted(direct):
                if d in graph and d not in APP_ALLOWED:
                    out.append(f"{app} depends on {d}, which is not in the allowed set {APP_ALLOWED}")
    for svc in SVC:
        other_svc = tuple(s for s in SVC if s != svc)
        need_none(svc, other_svc, "the two service crates must not depend on each other")
    if BOOKS_CRATE in graph:
        for d in sorted(closure(graph, BOOKS_CRATE)):
            out.append(f"{BOOKS_CRATE} depends (transitively) on {d}: the book table is a leaf, it names no other crate of the workspace")
    for crate in LOWER:
        need_none(crate, (*SHELLS, *APPS, "doc-interleave", "doc-md", "doc-docx"), "the lower crates of the new code stay below the shells, the apps and DOC's interleaver")
    if SCHEME_CRATE in graph:
        for d in sorted(closure(graph, SCHEME_CRATE)):
            if d not in SCHEME_ALLOWED:
                out.append(f"{SCHEME_CRATE} depends (transitively) on {d}, which is not in the allowed set {SCHEME_ALLOWED}: the scheme crate reads kitchen's canon and the USFM model, nothing of the shells, apps or DOC's interleaver")
        need_none(SCHEME_CRATE, ("doc-canon", "doc-kitchen", "doc-lookup"), "the scheme crate does not go through DOC's kitchen adapters")
    # guard rail 5 of the interleave scout: the interleaver is kitchen-free; what it needs of the numbering arrives as plain data (a plan the shell resolves), not as an import
    need_none("doc-interleave", (SCHEME_CRATE,), "the interleaver stays free of kitchen: the verse pairing reaches it as data, not through the scheme crate")
    for crate, deps in sorted(graph.items()):
        if "canon" in deps and crate not in CANON_DIRECT:
            out.append(f"{crate} names kitchen's `canon` directly: only {CANON_DIRECT} do (verse numbering goes through {SCHEME_CRATE}, the book table through doc-books)")
    if WORDTABLE in graph:
        for d in sorted(closure(graph, WORDTABLE)):
            if d not in WORDTABLE_ALLOWED:
                out.append(f"{WORDTABLE} depends (transitively) on {d}, which is not in the allowed set {WORDTABLE_ALLOWED}: the writer takes the container and escaping of doc-docx and nothing of DOC's interleaver, shells or apps")
    for crate in DOC_OWN:
        need_none(crate, NEW, "DOC's own path must not depend on the new crates")
    return out


def self_test() -> int:
    ok = {
        "doc-books": set(),
        "doc-model": {"doc-books"},
        "doc-usfm": {"doc-model"},
        "doc-verse": {"doc-usfm", "doc-contract", "doc-scheme"},
        "doc-scheme": {"doc-books", "doc-usfm"},
        "doc-contract": set(),
        "doc-passages": {"doc-verse", "doc-model"},
        "doc-stet": {"doc-verse", "doc-model"},
        "doc-app": {"doc-model"},
        "doc-interleave": {"doc-model"},
        "doc-canon": {"doc-usfm", "doc-interleave"},
        "doc-look": set(),
        "doc-docx": {"doc-look"},
        "doc-wordtable": {"doc-docx", "doc-look"},
        "doc-passages-handler": {"doc-passages", "doc-wordtable"},
    }
    if violations(ok):
        print("self-test: the clean graph was refused:", violations(ok))
        return 1
    cases: dict[str, Graph] = {
        "passages on stet": {**ok, "doc-passages": {"doc-verse", "doc-stet"}},
        "stet on passages, transitively": {**ok, "doc-mid": {"doc-passages"}, "doc-stet": {"doc-mid"}},
        "app on a shell": {**ok, "doc-shell": set(), "doc-passages": {"doc-verse", "doc-shell"}},
        "app on the interleaver through doc-canon": {**ok, "doc-passages": {"doc-canon"}},
        "app on a crate outside the allowed set": {**ok, "doc-jobs": set(), "doc-stet": {"doc-jobs"}},
        "svc on svc": {**ok, "doc-passages-svc": {"doc-stet-svc"}, "doc-stet-svc": set()},
        "doc-verse on doc-canon": {**ok, "doc-verse": {"doc-canon"}},
        "DOC's shell on a new crate": {**ok, "doc-shell": {"doc-verse"}},
        "app on the table writer (reaches doc-docx)": {**ok, "doc-passages": {"doc-verse", "doc-wordtable"}},
        "table writer on the interleaver": {**ok, "doc-wordtable": {"doc-docx", "doc-interleave"}},
        "table writer on a shell": {**ok, "doc-wordtable": {"doc-docx", "doc-app"}},
        "table writer on an app": {**ok, "doc-wordtable": {"doc-docx", "doc-passages"}},
        "table writer on the markdown engine": {**ok, "doc-md": set(), "doc-wordtable": {"doc-docx", "doc-look", "doc-md"}},
        "DOC's look on the table writer": {**ok, "doc-look": {"doc-wordtable"}},
        "DOC's docx writer on the table writer": {**ok, "doc-docx": {"doc-look", "doc-wordtable"}},
        "the book table on the model": {**ok, "doc-books": {"doc-model"}},
        "the book table on the interleaver": {**ok, "doc-books": {"doc-interleave"}},
        "the scheme crate on a shell": {**ok, "doc-shell": set(), "doc-scheme": {"doc-books", "doc-usfm", "doc-shell"}},
        "the scheme crate on the interleaver": {**ok, "doc-scheme": {"doc-books", "doc-usfm", "doc-interleave"}},
        "the scheme crate on an app": {**ok, "doc-scheme": {"doc-books", "doc-usfm", "doc-passages"}},
        "the scheme crate on DOC's kitchen adapter": {**ok, "doc-scheme": {"doc-books", "doc-usfm", "doc-canon"}},
        "the interleaver on the scheme crate": {**ok, "doc-interleave": {"doc-model", "doc-scheme"}},
        "an app naming canon directly": {**ok, "doc-passages": {"doc-verse", "doc-model", "canon"}},
        "the verse layer naming canon directly": {**ok, "doc-verse": {"doc-usfm", "doc-scheme", "canon"}},
        "the interleaver naming canon directly": {**ok, "doc-interleave": {"doc-model", "canon"}},
    }
    bad = 0
    for label, graph in cases.items():
        if not violations(graph):
            print(f"self-test: the rule for `{label}` did not fire")
            bad = 1
    if not bad:
        print(f"self-test: the clean graph passes and all {len(cases)} violations are caught")
    return bad


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    graph = read_graph(CRATES)
    found = violations(graph)
    for v in found:
        print(v)
    present = [c for c in (*APPS, *SVC, *LOWER) if c in graph]
    print(f"checked {len(graph)} crates; seam crates present: {', '.join(present) or 'none'}; {len(found)} violation(s)")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
