"""The logical-CSS lint: the frontends that the Rust stack serves use no physical-direction Tailwind class and no physical-direction CSS property, so a right-to-left
language (Arabic, Persian, Urdu) mirrors the page by itself (docs/L10N.md, "Direction").

Scope (every `.svelte`, `.pcss`, `.css`, `.html` file; comments are not read):

* `platform-rs/frontend-kit/src`, `platform-rs/frontend-passages/src`, `platform-rs/frontend-stet/src`;
* DOC's own `frontend/src` **without** the copies the Python stack keeps (`routes/passages`, `routes/stet`, `lib/passages`, `lib/stet`: the gateway sends `/passages` and
  `/stet` to the new apps and `PUBLIC_L10N_WEB` is unset in the Python image, so those copies never leave left to right; decision G9 of the plan: leave them alone), and
  without `lib/kit` and `lib/catalog` (byte-identical copies of the kit and of the catalogs, kept so by a doc-l10n test).

Forbidden, with the logical form each has (`--fix` rewrites the ones marked *auto*):

* `ml-N mr-N pl-N pr-N` (any variant prefix, `-ml-N`) -> `ms-N me-N ps-N pe-N` *auto*;
* `text-left text-right` -> `text-start text-end` *auto*; `float-left/right`, `clear-left/right` -> `-start/-end` *auto*;
* `left-N right-N` -> `start-N end-N` *auto*;
* `rounded-l rounded-r rounded-tl rounded-tr rounded-bl rounded-br` -> `rounded-s rounded-e rounded-ss rounded-se rounded-es rounded-ee` *auto*;
* `border-l border-r` -> `border-s border-e` *auto*;
* `space-x-N`, `divide-x`, `translate-x-N` (a slide that must reverse: use `rtl:` beside it, `rtl:-translate-x-N`, or flex `gap-N`) and `origin-left/right`: by hand;
* the CSS properties `margin-left/right`, `padding-left/right`, `border-left/right` (and `-color/-style/-width`), the four physical `border-*-radius`, `left:`, `right:`,
  `text-align: left|right`, `float: left|right`, `clear: left|right` -> the `inline-start/end` forms *auto* (`inset-inline-start`, `text-align: start`).

A `translate-x-N` with an `rtl:` twin on the same line (`translate-x-4 rtl:-translate-x-4`) is a slide already reversed. A variant that already says which direction it is for (`rtl:` or `ltr:`) is a deliberate physical rule and is not reported.

Today's exceptions are in BASELINE (`file: [tokens]`); the check fails on a violation that is not in it and on an entry that no longer occurs: the baseline only shrinks.

    python ci/check_logical_css.py              the check (exit 1 on a violation)
    python ci/check_logical_css.py --fix [PATH...]  rewrite the *auto* forms in place (only under the PATHs, relative to the repository root, if given)
    python ci/check_logical_css.py --self-test  the rules fire on synthetic files and the fix gives the logical form

No third-party packages; mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
ROOTS = (
    REPO / "platform-rs" / "frontend-kit" / "src",
    REPO / "platform-rs" / "frontend-passages" / "src",
    REPO / "platform-rs" / "frontend-stet" / "src",
    REPO / "frontend" / "src",
)
# DOC's `frontend/src`: the Python stack's own copies of the Passages and STET pages (they never leave left to right), and the two byte-identical copies
SKIPPED = ("routes/passages/", "routes/stet/", "lib/passages/", "lib/stet/", "lib/kit/", "lib/catalog/")
EXTENSIONS = (".svelte", ".pcss", ".css", ".html")

# directories (relative to the repository root) not converted yet: the conversion goes in four steps (W1 a to d of the plan) and each removes its directory here; empty at the end
PENDING: tuple[str, ...] = ()

# today's exceptions, as `path relative to the repository root` -> the physical tokens still in it (each is removed by the step named beside it)
BASELINE: dict[str, tuple[str, ...]] = {}

# a class token: optional variants (`lg:`, `hover:`, `[&>div]:`), `!`, `-`, then the utility
_VARIANTS = r"(?:(?:\[[^\]\s]*\]|[\w-]+):)*"
_VALUE = r"(?:-[\w./\[\]%#,-]+)?"
_NAMES = (
    r"(?:m[lr]|p[lr]|left|right|text-left|text-right|float-left|float-right|clear-left|clear-right|rounded-(?:l|r|tl|tr|bl|br)|border-[lr]|space-x|divide-x"
    r"|translate-x|origin-(?:left|right))"
)
CLASS_RE = re.compile(r"(?<![\w.$:/-])(" + _VARIANTS + r")(!?-?)(" + _NAMES + r")(" + _VALUE + r")(?![\w-])")
# `left`, `right`, `ml`... alone are words, not utilities: these names are a class only with a value (`left-1`, `ml-2`)
_NEEDS_VALUE = frozenset({"left", "right", "ml", "mr", "pl", "pr", "space-x", "translate-x"})
_NO_VALUE = frozenset({"text-left", "text-right", "float-left", "float-right", "clear-left", "clear-right", "origin-left", "origin-right"})
_INSET_VALUE_RE = re.compile(r"-(?:\d|\[|auto$|full$|px$)")

AUTO = {
    "ml": "ms", "mr": "me", "pl": "ps", "pr": "pe",
    "left": "start", "right": "end",
    "text-left": "text-start", "text-right": "text-end",
    "float-left": "float-start", "float-right": "float-end",
    "clear-left": "clear-start", "clear-right": "clear-end",
    "rounded-l": "rounded-s", "rounded-r": "rounded-e",
    "rounded-tl": "rounded-ss", "rounded-tr": "rounded-se", "rounded-bl": "rounded-es", "rounded-br": "rounded-ee",
    "border-l": "border-s", "border-r": "border-e",
}  # fmt: skip

CSS_AUTO = {
    "margin-left": "margin-inline-start", "margin-right": "margin-inline-end",
    "padding-left": "padding-inline-start", "padding-right": "padding-inline-end",
    "border-left": "border-inline-start", "border-right": "border-inline-end",
    "border-top-left-radius": "border-start-start-radius", "border-top-right-radius": "border-start-end-radius",
    "border-bottom-left-radius": "border-end-start-radius", "border-bottom-right-radius": "border-end-end-radius",
    "left": "inset-inline-start", "right": "inset-inline-end",
}  # fmt: skip
CSS_RE = re.compile(
    r"(?<![\w-])(margin-left|margin-right|padding-left|padding-right|border-left(?:-(?:color|style|width))?|border-right(?:-(?:color|style|width))?"
    r"|border-top-left-radius|border-top-right-radius|border-bottom-left-radius|border-bottom-right-radius)(?=\s*:)"
)
CSS_BARE_RE = re.compile(r"(?<![\w-])(left|right)(?=\s*:\s*[-\w.%(])")  # `left: 0` (the inset), not a selector or a `.left` word
CSS_VALUE_RE = re.compile(r"(?<![\w-])(text-align|float|clear)(\s*:\s*)(left|right)\b")
COMMENT_RE = re.compile(r"<!--.*?-->|/\*.*?\*/|(?m:^[ \t]*//[^\n]*$)", re.DOTALL)


def blank_comments(text: str) -> str:
    """The text with every comment replaced by spaces and newlines, so line numbers stay."""
    return COMMENT_RE.sub(lambda m: re.sub(r"[^\n]", " ", m.group(0)), text)


def _has_rtl_twin(text: str, m: re.Match[str]) -> bool:
    start = text.rfind("\n", 0, m.start()) + 1
    end = text.find("\n", m.end())
    return re.search(r"(?<![\w-])rtl:-?translate-x-", text[start : end if end >= 0 else len(text)]) is not None


def class_tokens(text: str) -> list[tuple[int, str, str, str]]:
    """(offset, full token, new token or '', kind) of every physical class in `text`: kind is `auto` or `hand`."""
    found: list[tuple[int, str, str, str]] = []
    for m in CLASS_RE.finditer(text):
        variants, sign, name, value = m.groups()
        if re.search(r"(?:^|:)(?:rtl|ltr):", variants):
            continue  # a deliberate physical rule for one direction
        if name in _NEEDS_VALUE and not value:
            continue
        if name == "translate-x" and not variants and _has_rtl_twin(text, m):
            continue  # a slide that is reversed for right to left on the same line (`translate-x-4 rtl:-translate-x-4`)
        if name in _NO_VALUE and value:
            continue  # `text-left-bar` is not `text-left`
        if name in ("left", "right") and not _INSET_VALUE_RE.match(value):
            continue  # `right-arrow` is not an inset
        if name in AUTO:
            found.append((m.start(), m.group(0), variants + sign + AUTO[name] + value, "auto"))
        else:
            found.append((m.start(), m.group(0), "", "hand"))
    return found


def css_hits(text: str) -> list[tuple[int, str, str, str]]:
    found: list[tuple[int, str, str, str]] = []
    for m in CSS_RE.finditer(text):
        found.append((m.start(), m.group(1), _logical_css(m.group(1)), "auto"))
    for m in CSS_BARE_RE.finditer(text):
        found.append((m.start(), m.group(1), CSS_AUTO[m.group(1)], "auto"))
    for m in CSS_VALUE_RE.finditer(text):
        found.append((m.start(), m.group(0), m.group(1) + m.group(2) + ("start" if m.group(3) == "left" else "end"), "auto"))
    return found


def _logical_css(prop: str) -> str:
    suffix = re.search(r"-(color|style|width)$", prop)
    base = prop[: suffix.start()] if suffix else prop
    return CSS_AUTO[base] + (suffix.group(0) if suffix else "")


def in_scope(path: Path) -> bool:
    if path.suffix not in EXTENSIONS or not path.is_file():
        return False
    parts = path.parts
    if "node_modules" in parts or ".svelte-kit" in parts:
        return False
    for root in ROOTS:
        if root in path.parents:
            rel = path.relative_to(root).as_posix()
            return not (root == REPO / "frontend" / "src" and rel.startswith(SKIPPED))
    return False


def files(only: tuple[str, ...] = ()) -> list[Path]:
    """Every file in scope; `only` (paths relative to the repository root, a file or a directory) narrows it, so `--fix` can convert one slice at a time."""
    out: list[Path] = []
    for root in ROOTS:
        if root.is_dir():
            out.extend(p for p in sorted(root.rglob("*")) if in_scope(p))
    if only:
        prefixes = tuple((REPO / o).as_posix() for o in only)
        out = [p for p in out if any(p.as_posix() == x or p.as_posix().startswith(x.rstrip("/") + "/") for x in prefixes)]
    return out


def scan_text(text: str) -> list[tuple[int, str, str, str]]:
    clean = blank_comments(text)
    hits = class_tokens(clean) + css_hits(clean)
    return sorted(hits)


def line_of(text: str, offset: int) -> int:
    return text.count("\n", 0, offset) + 1


def fix_text(text: str) -> str:
    """The text with every *auto* physical class and property rewritten to its logical form (comments are left as they are)."""
    clean = blank_comments(text)
    edits = [(o, t, n) for o, t, n, kind in class_tokens(clean) + css_hits(clean) if kind == "auto"]
    out = text
    for offset, token, new in sorted(edits, reverse=True):
        assert out[offset : offset + len(token)] == token, (offset, token)
        out = out[:offset] + new + out[offset + len(token) :]
    return out


def pending(rel: str) -> bool:
    return any(rel.startswith(p.rstrip("/") + "/") for p in PENDING)


def check() -> int:
    violations: list[str] = []
    seen: dict[str, list[str]] = {}
    for path in files():
        rel = path.relative_to(REPO).as_posix()
        if pending(rel):
            continue
        text = path.read_text(encoding="utf-8")
        for offset, token, new, kind in scan_text(text):
            seen.setdefault(rel, []).append(token)
            allowed = BASELINE.get(rel, ())
            if token in allowed:
                continue
            fix = f"use `{new}`" if new else "needs a by-hand logical form (`rtl:` beside it, or `gap`)"
            violations.append(f"{rel}:{line_of(text, offset)}: physical `{token}`: {fix}" + (" (--fix does it)" if kind == "auto" else ""))
    for rel, tokens in BASELINE.items():
        for token in tokens:
            if token not in seen.get(rel, []):
                violations.append(f"{rel}: baseline entry `{token}` no longer occurs: remove it from BASELINE (the baseline only shrinks)")
    for v in violations:
        print(v)
    if violations:
        print(f"\n{len(violations)} problem(s): physical-direction CSS in a frontend the Rust stack serves (docs/L10N.md, Direction)")
        return 1
    left = [p for p in PENDING]
    print(f"logical CSS: {len([f for f in files() if not pending(f.relative_to(REPO).as_posix())])} files, no physical-direction class or property" + (f" (not converted yet: {', '.join(left)})" if left else ""))
    return 0


def fix(only: tuple[str, ...]) -> int:
    changed = 0
    for path in files(only):
        text = path.read_text(encoding="utf-8")
        new = fix_text(text)
        if new != text:
            path.write_text(new, encoding="utf-8")
            changed += 1
            print(f"fixed {path.relative_to(REPO).as_posix()}")
    print(f"{changed} file(s) rewritten")
    return 0


def self_test() -> int:
    cases: list[tuple[str, str, str]] = [
        # (source, expected after --fix, label)
        ('<div class="ml-2 mr-4 pl-1 pr-8">', '<div class="ms-2 me-4 ps-1 pe-8">', "margins and paddings"),
        ('<div class="-ml-2 lg:ml-4 hover:!pl-2 sm:-mr-1">', '<div class="-ms-2 lg:ms-4 hover:!ps-2 sm:-me-1">', "negative, variants and important"),
        ('<div class="text-right text-left">', '<div class="text-end text-start">', "text align"),
        ('<div class="absolute -right-0.5 -top-0.5 left-1 right-0">', '<div class="absolute -end-0.5 -top-0.5 start-1 end-0">', "insets"),
        ('<div class="rounded-l-md rounded-r-md rounded-tl-lg rounded-br">', '<div class="rounded-s-md rounded-e-md rounded-ss-lg rounded-ee">', "radii"),
        ('<div class="border-r-2 border-l border-x-2 border-b-2 border-[#015ad9]">', '<div class="border-e-2 border-s border-x-2 border-b-2 border-[#015ad9]">', "borders"),
        ('<style>\n  .a { margin-left: 12px; padding-right: 1px; border-left-width: 2px; left: 0; text-align: right; }\n</style>',
         '<style>\n  .a { margin-inline-start: 12px; padding-inline-end: 1px; border-inline-start-width: 2px; inset-inline-start: 0; text-align: end; }\n</style>', "css"),
        ('<div class="translate-x-4 rtl:-translate-x-4">', '<div class="translate-x-4 rtl:-translate-x-4">', "a slide with its rtl twin"),
        ('<div class="rtl:ml-2 ltr:mr-2 rtl:-translate-x-4">', '<div class="rtl:ml-2 ltr:mr-2 rtl:-translate-x-4">', "a deliberate rtl: or ltr: rule is kept"),
        ('<div class="rounded-lg rounded-md bg-left text-left-bar flex-row justify-start ms-2 pe-2 mx-2 px-2 left-to-right">', '<div class="rounded-lg rounded-md bg-left text-left-bar flex-row justify-start ms-2 pe-2 mx-2 px-2 left-to-right">', "nothing to fix"),
        ('<!-- ml-2 text-right -->\n// pl-1\n/* margin-left: 1px */', '<!-- ml-2 text-right -->\n// pl-1\n/* margin-left: 1px */', "comments are not read"),
        ('<p>left and right are words; turn left. ml and pl too.</p>', '<p>left and right are words; turn left. ml and pl too.</p>', "words in text"),
    ]  # fmt: skip
    failures = 0
    for source, expected, label in cases:
        got = fix_text(source)
        if got != expected:
            failures += 1
            print(f"FAIL {label}:\n  got      {got!r}\n  expected {expected!r}")
        again = scan_text(got)
        if [h for h in again if h[3] == "auto"]:
            failures += 1
            print(f"FAIL {label}: still has a physical form after the fix: {again!r}")
    by_hand = [t for _, t, _, k in scan_text('<div class="space-x-2 translate-x-4 -translate-x-1 divide-x origin-left">') if k == "hand"]
    if by_hand != ["space-x-2", "translate-x-4", "-translate-x-1", "divide-x", "origin-left"]:
        failures += 1
        print(f"FAIL by-hand tokens: {by_hand!r}")
    if failures:
        print(f"{failures} self-test failure(s)")
        return 1
    print(f"self-test: {len(cases) + 1} cases pass")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    if "--fix" in argv:
        return fix(tuple(a for a in argv if not a.startswith("--")))
    return check()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
