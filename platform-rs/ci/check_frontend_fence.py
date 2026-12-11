"""The frontend fence, level L1 (docs/STET-PASSAGES-SEAMS.md, section 5): STET and Passages frontend code may not import from DOC's stores or from each other,
and may import from the rest of DOC's frontend only the presentational files on the allowlist below.

Scope: `frontend/src/lib/stet`, `frontend/src/routes/stet`, `frontend/src/lib/passages`, `frontend/src/routes/passages` (.ts, .js, .svelte). Every static import,
re-export and dynamic `import('...')` is resolved (`$lib/...`, relative paths) and classified:

* inside the file's own app (`lib/<app>/`, `routes/<app>/`): allowed;
* the other app: a violation (cross-app);
* `lib/stores/**` (DOC's `BooksStore`, `LanguagesStore`, `ResourceTypesStore`, ...): a violation (DOC store);
* another file under `lib/` or `src/`: allowed only if it is on SHARED_PRESENTATIONAL (props and slots, no stores, no fetch); otherwise a violation;
* a package: only SvelteKit's own (`$app/*`, `$env/*`), `svelte`, `svelte/*`, `logrocket` and `zod`.

Today's violations are recorded in BASELINE (each is a stage 4 or stage 7 task: the new package replaces the import). The check fails on a violation that is not in
the baseline (the fence holds) and on a baseline entry that no longer occurs (the baseline only shrinks).

    python ci/check_frontend_fence.py            the check (exit 1 on a violation)
    python ci/check_frontend_fence.py --report   what stage 4 and 7 need: the shared files each app uses, the environment variables, the fetch call sites
    python ci/check_frontend_fence.py --self-test  the rules fire on synthetic files

**The packages (stage 4).** `platform-rs/frontend-passages/src` and `platform-rs/frontend-kit/src` are checked on their own, with no baseline (they start clean and stay clean):

* a file of the Passages package imports only: its own files (`$lib/...`, relative paths that stay inside `src`), the kit (`$kit/<file>` that exists), SvelteKit's own
  (`$app/*`, `$env/*`), `svelte`, `svelte/*`, `logrocket` and `zod`; never DOC's frontend, DOC's stores (`$lib/stores/*`), another app (`$lib/stet*`), nor a path outside
  `src`; and a `$lib` or `$kit` import must name a file that exists;
* a file of the kit is presentational: relative imports inside the kit, `$app/*`, `svelte`, `svelte/*`; no `$lib`, `$kit`, `$env`, no store and no `fetch(`, with two named exceptions: `findingsLoad.ts` (the one fetch of the findings list for the DOC, STET and Passages pages, kept apart from the pure `findings.ts`; it imports only `svelte/store` and `findings.ts`) and `noBible.ts` (the early warning for a language with no Bible
  text, one fetch helper and its stores for the STET and Passages pages, written once because the captain's rule is one implementation of what the apps share; the route is a
  parameter, the file imports only `svelte/store`).

The same rules are enforced in the package by ESLint (`no-restricted-imports`, `npm run lint:fence`).

No third-party packages; mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import posixpath
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SRC = REPO / "frontend" / "src"
PASSAGES_SRC = REPO / "platform-rs" / "frontend-passages" / "src"
STET_SRC = REPO / "platform-rs" / "frontend-stet" / "src"
KIT_SRC = REPO / "platform-rs" / "frontend-kit" / "src"

APPS = ("stet", "passages")
EXTENSIONS = (".ts", ".js", ".svelte")

# the thin kit of the L2 design: presentational files (props and slots only: no store, no fetch, no `$env`), and the global stylesheet
SHARED_PRESENTATIONAL = frozenset(
    {
        "lib/BackButton.svelte",
        "lib/BookIcon.svelte",
        "lib/CheckIcon.svelte",
        "lib/CloseIcon.svelte",
        "lib/EditIcon.svelte",
        "lib/ErrorAlertIcon.svelte",
        "lib/GlobeIcon.svelte",
        "lib/LeftArrowIcon.svelte",
        "lib/Modal.svelte",
        "lib/NextButton.svelte",
        "lib/ProgressIndicator.svelte",
        "lib/RightArrowIcon.svelte",
        "lib/WizardBasketModal.svelte",
        "app.pcss",
    }
)
ALLOWED_PACKAGES = ("svelte", "logrocket", "zod")
ALLOWED_PACKAGE_PREFIXES = ("$app/", "$env/", "svelte/")

# today's violations: (importing file relative to frontend/src, the resolved target relative to frontend/src, or the package).
# Each is removed by the stage that replaces the import (4 for Passages, 7 for STET); the check fails when one is fixed and left here.
BASELINE: frozenset[tuple[str, str]] = frozenset(
    {
        # STET: DOC's language picker component (stage 7: into the kit if it has no store, else into frontend-stet)
        ("routes/stet/source_languages/+page.svelte", "lib/LanguageSearch.svelte"),
        ("routes/stet/target_languages/[lang0_code]/+page.svelte", "lib/LanguageSearch.svelte"),
        # Passages: DOC's book list, language list component and helpers (stage 4: the generated client and the kit replace them)
        ("lib/passages/PassagesBasket.svelte", "lib/bible-books"),
        ("routes/passages/language/+page.svelte", "lib/Languages.svelte"),
        ("routes/passages/passages/+page.svelte", "lib/utils"),
        ("routes/passages/settings/GenerateDocument.svelte", "lib/camel-to-snake-case-util"),
        ("routes/passages/settings/GenerateDocument.svelte", "lib/bible-books"),
        # Passages imports STET's helpers: the one cross-app coupling today (the design's census missed it; stage 4 moves the helper out)
        ("routes/passages/language/DesktopLanguageDisplay.svelte", "lib/stet/utils"),
        ("routes/passages/language/MobileLanguageDisplay.svelte", "lib/stet/utils"),
    }
)

IMPORT_RE = re.compile(r"""(?:\bimport|\bexport)\s+(?:[^'";]*?\sfrom\s+)?['"]([^'"]+)['"]""")
DYNAMIC_RE = re.compile(r"""\bimport\(\s*['"]([^'"]+)['"]\s*\)""")


def app_of(rel: str) -> str | None:
    for app in APPS:
        if rel.startswith((f"lib/{app}/", f"routes/{app}/")):
            return app
    return None


# the kit files that may call `fetch(`: the shared early warning and the shared findings loader (see the docstring)
KIT_MAY_FETCH = frozenset({"noBible.ts", "findingsLoad.ts"})

COMMENT_RE = re.compile(r"(?m)^[ \t]*//.*$|/\*.*?\*/|<!--.*?-->", re.DOTALL)


def specifiers(text: str) -> list[str]:
    text = COMMENT_RE.sub("", text)  # a commented-out import is not an import
    return [m.group(1) for m in IMPORT_RE.finditer(text)] + [m.group(1) for m in DYNAMIC_RE.finditer(text)]


def resolve(importer: str, spec: str) -> str | None:
    """The path relative to frontend/src, or None for a package."""
    if spec.startswith("$lib/"):
        return "lib/" + spec[len("$lib/") :]
    if spec.startswith("."):
        return posixpath.normpath(posixpath.join(posixpath.dirname(importer), spec))
    return None


def classify(importer: str, spec: str) -> str | None:
    """None when allowed, else the reason."""
    mine = app_of(importer)
    target = resolve(importer, spec)
    if target is None:
        if spec in ALLOWED_PACKAGES or spec.startswith(ALLOWED_PACKAGE_PREFIXES):
            return None
        return f"package `{spec}` is not on the allowlist"
    theirs = app_of(target)
    if theirs is not None:
        return None if theirs == mine else f"cross-app import of the {theirs} app"
    if target.startswith("lib/stores/") or target == "lib/stores":
        return "DOC store"
    if target in SHARED_PRESENTATIONAL or any(target + ext in SHARED_PRESENTATIONAL for ext in ("", *EXTENSIONS)):
        return None
    if target.startswith("./$types") or target.endswith("/$types") or posixpath.basename(target) == "$types":
        return None
    return "not on the shared presentational allowlist"


def scan(src: Path) -> list[tuple[str, str, str]]:
    """(importing file, target, reason) for every violation under src."""
    found: list[tuple[str, str, str]] = []
    for app in APPS:
        for root in (src / "lib" / app, src / "routes" / app):
            if not root.is_dir():
                continue
            for path in sorted(root.rglob("*")):
                if not path.is_file() or path.suffix not in EXTENSIONS:
                    continue
                rel = path.relative_to(src).as_posix()
                for spec in specifiers(path.read_text(encoding="utf-8")):
                    reason = classify(rel, spec)
                    if reason is not None:
                        target = resolve(rel, spec) or spec
                        found.append((rel, _bare(target), reason))
    return found


def _exists(base: Path, target: str) -> bool:
    return any((base / (target + ext)).is_file() for ext in ("", ".ts", ".js", ".svelte"))


def classify_package(rel: str, spec: str, pkg: Path, kit: Path, in_kit: bool, own_apps: bool = False) -> str | None:
    """The rule for a file of frontend-passages (in_kit False) or of frontend-kit (in_kit True); None when allowed."""
    if spec.startswith("$lib"):
        if in_kit:
            return "the kit is presentational: it does not import $lib"
        target = "lib/" + spec[len("$lib/") :] if spec.startswith("$lib/") else "lib"
        # frontend-stet (own_apps): its stores and `$lib/stet` are copies inside the package, so they are its own files, not DOC's
        if target.startswith(("lib/stores", "lib/stet")) and not own_apps:
            return "DOC store or another app (the Passages stores live in $lib/passages/stores)"
        return None if _exists(pkg, target) else f"{spec} names no file of the package"
    if spec.startswith("$kit/"):
        if in_kit:
            return "the kit imports its own files relatively"
        return None if _exists(kit, spec[len("$kit/") :]) else f"{spec} names no file of the kit"
    if spec.startswith("$env/") and in_kit:
        return "the kit is presentational: no $env"
    if spec.startswith("."):
        base = kit if in_kit else pkg
        target = posixpath.normpath(posixpath.join(posixpath.dirname(rel), spec))
        if target.startswith(".."):
            return "reaches outside " + ("the kit" if in_kit else "the package's src")
        if "/stores/" in "/" + target and in_kit:
            return "the kit is presentational: no store"
        return None if _exists(base, target) or target.endswith("$types") else f"{spec} names no file"
    if spec.startswith("$app/") or spec in ("svelte",) or spec.startswith("svelte/") or spec.startswith("$env/"):
        return None
    if not in_kit and spec in ("logrocket", "zod"):
        return None
    return f"package `{spec}` is not on the allowlist"


def scan_package(pkg: Path, kit: Path, name: str = "frontend-passages", own_apps: bool = False) -> list[str]:
    out: list[str] = []
    for root, in_kit in ((pkg, False), (kit, True)):
        if not root.is_dir():
            continue
        for path in sorted(root.rglob("*")):
            if not path.is_file() or path.suffix not in EXTENSIONS or path.name.endswith(".d.ts"):
                continue
            rel = path.relative_to(root).as_posix()
            text = path.read_text(encoding="utf-8")
            where = ("frontend-kit/" if in_kit else name + "/") + rel
            for spec in specifiers(text):
                reason = classify_package(rel, spec, pkg, kit, in_kit, own_apps and not in_kit)
                if reason is not None:
                    out.append(f"{where}: imports {spec}: {reason}")
            if in_kit and rel not in KIT_MAY_FETCH and re.search(r"\bfetch\(", COMMENT_RE.sub("", text)):
                out.append(f"{where}: the kit does not fetch")
    return out


def _bare(target: str) -> str:
    for ext in (".ts", ".js"):
        if target.endswith(ext):
            return target[: -len(ext)]
    return target


def check(found: list[tuple[str, str, str]], baseline: frozenset[tuple[str, str]]) -> list[str]:
    out: list[str] = []
    seen = {(f, t) for f, t, _ in found}
    for f, t, reason in found:
        if (f, t) not in baseline:
            out.append(f"{f}: imports {t}: {reason}")
    for f, t in sorted(baseline - seen):
        out.append(f"baseline entry no longer occurs, remove it: {f} -> {t}")
    return out


def report(src: Path) -> int:
    print("# Shared files each app imports (the thin kit's candidates) and what the L2 packages need\n")
    shared: dict[str, dict[str, set[str]]] = {app: {} for app in APPS}
    env: dict[str, list[str]] = {app: [] for app in APPS}
    fetches: dict[str, list[str]] = {app: [] for app in APPS}
    for app in APPS:
        for root in (src / "lib" / app, src / "routes" / app):
            for path in sorted(root.rglob("*")):
                if not path.is_file() or path.suffix not in EXTENSIONS:
                    continue
                rel = path.relative_to(src).as_posix()
                text = path.read_text(encoding="utf-8")
                for spec in specifiers(text):
                    target = resolve(rel, spec)
                    if target is not None and app_of(target) is None:
                        shared[app].setdefault(_bare(target), set()).add(rel)
                    if spec.startswith("$env/"):
                        env[app].append(f"{rel} ({spec})")
                for n, line in enumerate(text.splitlines(), 1):
                    if re.search(r"\bfetch\(", line):
                        fetches[app].append(f"{rel}:{n}")
    for app in APPS:
        print(f"## {app}\n")
        print("shared files imported (file: importers):")
        for target in sorted(shared[app]):
            print(f"  {target}: {len(shared[app][target])}")
        print(f"$env imports: {len(env[app])} files")
        print(f"fetch( call sites: {len(fetches[app])}")
        for f in fetches[app]:
            print(f"  {f}")
        print()
    both = sorted(set(shared["stet"]) & set(shared["passages"]))
    print("used by both apps (the kit):", ", ".join(both) or "none")
    return 0


def self_test() -> int:
    bad = 0

    def expect(importer: str, spec: str, want_violation: bool) -> None:
        nonlocal bad
        got = classify(importer, spec) is not None
        if got != want_violation:
            print(f"self-test: {importer} imports {spec}: expected {'a violation' if want_violation else 'allowed'}")
            bad = 1

    expect("lib/stet/utils.ts", "$lib/stet/stores/LanguagesStore", False)
    expect("routes/stet/+page.svelte", "$lib/passages/stores/PassagesStore", True)
    expect("routes/passages/+page.svelte", "$lib/stet/utils", True)
    expect("routes/passages/+page.svelte", "../stet/+page.svelte", True)
    expect("routes/stet/+page.svelte", "$lib/stores/BooksStore", True)
    expect("routes/stet/+page.svelte", "$lib/NextButton.svelte", False)
    expect("routes/stet/+page.svelte", "$lib/utils", True)
    expect("routes/stet/settings/+page.svelte", "../source_languages/+page.svelte", False)
    expect("routes/stet/+page.svelte", "../../app.pcss", False)
    expect("routes/stet/+page.svelte", "$app/stores", False)
    expect("routes/stet/+page.svelte", "svelte/store", False)
    expect("routes/stet/+page.svelte", "lodash", True)
    if specifiers("import {\n a,\n b\n} from '$lib/x';\nexport * from './y'; const z = await import('./w');\nimport './v.css';") != ["$lib/x", "./y", "./v.css", "./w"]:
        print("self-test: the import scanner missed a form")
        bad = 1
    if check([("a", "lib/stores/X", "DOC store")], frozenset()) == []:
        print("self-test: a new violation was not reported")
        bad = 1
    if check([], frozenset({("a", "b")})) == []:
        print("self-test: a stale baseline entry was not reported")
        bad = 1
    # the packages (stage 4): synthetic trees
    import tempfile

    with tempfile.TemporaryDirectory() as td:
        pkg, kit = Path(td) / "p", Path(td) / "k"
        (pkg / "lib").mkdir(parents=True)
        kit.mkdir()
        (pkg / "lib" / "a.ts").write_text("export const a = 1\n")
        (kit / "Icon.svelte").write_text("<svg />\n")
        for rel, spec, want in (
            ("routes/x/+page.svelte", "$lib/a", False),
            ("routes/x/+page.svelte", "$lib/missing", True),
            ("routes/x/+page.svelte", "$lib/stores/LanguagesStore", True),
            ("routes/x/+page.svelte", "$lib/stet/utils", True),
            ("routes/x/+page.svelte", "$kit/Icon.svelte", False),
            ("routes/x/+page.svelte", "$kit/Nope.svelte", True),
            ("routes/x/+page.svelte", "../../../../frontend/src/lib/utils", True),
            ("routes/x/+page.svelte", "$env/dynamic/public", False),
            ("routes/x/+page.svelte", "lodash", True),
            ("routes/x/+page.svelte", "zod", False),
        ):
            if (classify_package(rel, spec, pkg, kit, False) is not None) != want:
                print(f"self-test: package file {rel} imports {spec}: expected {'a violation' if want else 'allowed'}")
                bad = 1
        for spec, want in (("./Icon.svelte", False), ("$lib/a", True), ("$env/dynamic/public", True), ("../p/lib/a", True), ("$app/navigation", False)):
            if (classify_package("Other.svelte", spec, pkg, kit, True) is not None) != want:
                print(f"self-test: kit file imports {spec}: expected {'a violation' if want else 'allowed'}")
                bad = 1
    if not bad:
        print("self-test: the rules fire")
    return bad


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    if "--report" in argv:
        return report(SRC)
    found = scan(SRC)
    problems = check(found, BASELINE)
    package_problems = scan_package(PASSAGES_SRC, KIT_SRC)
    stet_problems = scan_package(STET_SRC, KIT_SRC, "frontend-stet", own_apps=True)
    package_problems = package_problems + stet_problems
    for p in problems + package_problems:
        print(p)
    print(f"frontend fence: {len(found)} import(s) outside the fence, {len(BASELINE)} in the baseline, {len(problems)} problem(s); packages frontend-passages, frontend-stet and frontend-kit: {len(package_problems)} problem(s)")
    return 1 if problems or package_problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
