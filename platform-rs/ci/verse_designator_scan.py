"""A read-only scan of what stands straight after the verse number of every `\\v` marker of every Bible USFM the product can read, without building a document.

    python ci/verse_designator_scan.py --out DIR [--catalog-json FILE | --languages-json FILE] [--from-dir DIR] [--workers 4] [--languages a,b] [--types ulb,reg] [--max-languages N]
    python ci/verse_designator_scan.py --emit-fixture FILE.usfm          # the fixture the Rust side runs (one case per chapter)
    python ci/verse_designator_scan.py --compare-rust FILE.jsonl         # the Rust run of that fixture against this script's port (exit 1 on a difference)
    python ci/verse_designator_scan.py --self-test

Why: DOC's USFM reading splits EVERY verse designator into the leading `N` or `N-M` and the rest (`split_designator`, crates/doc-usfm/src/usfm.rs: label `14`, the rest `Ɖeka` moves in front of the verse text, which STET and Passages
look up by the label), while the detector `verse-number-glued` (crates/doc-usfm/src/source_detect.rs, `glued_verse_numbers`) flags only some of what the split touches. Whether the split could be narrowed to what the detector
flags depends on how many real verses are in the classes the detector does not flag. This counts them. No product code is read or changed; the tool only reads the cloned `.usfm` files.

What is read: the repositories of the catalogue (`Primary` rows, as `ci/tw_survey.py` reads it) whose resource type is one the product reads as USFM (`doc_lookup::tables_gen::USFM_RESOURCE_TYPES`: avd ayt bpb blv cuv f10 nav reg tbi ugnt uhb ulb usfm),
every `**/*.usfm` of the clone (when there is none: the `.txt` files, as `find_usfm_files` does; their count is kept apart). Every `\\v` marker is taken the way the detector takes it (`\\\\v\\s*(\\d+)([^\\s\\\\]*)`): the number, and
the tail written straight after it with no white space. The tail is classified (the classes are the captain's, a to h, with sub-classes; see `classify`):

  a  nothing, or a clean designator: `5`, `5a` to `5c`, `5-6`, `5,6`, `5a-6b`, `1-2,4-6` (ASCII separators)
  b  one other letter: `5d`, and a one-letter WORD (`5I`, `5A`, pt/es/fr `5a`): a segment letter cannot be told from a one-letter word by the white space (a space follows both:
     `\\v 5I went` and `\\v 5a went` are the same shape); the scan adds what the neighbours say (a sibling `5b` in the chapter) and the case of the letter
  c  two or more letters (`7The`)
  d  a glued range or list (`10-11Ɛword`, `10-11Word`)
  e  punctuation, a quote or a bracket (`2"Text`, `3(`, `4“`, `5«`)
  f  `:` `.` `)` or a digit after a letter (`3:4`, `5.`, `5)`): the dot is its own sub-class
  g  a Unicode direction mark or a zero-width / format character next to the number or inside the tail
  h  anything else (a dangling `-`, an en-dash range, a leading zero, a non-ASCII digit, no number at all)

For each class: verses, books and repositories per language and in total, and 3 samples per class and language (resource, book, chapter:verse, the raw 30 characters). The CURRENT behaviour is computed with an exact port
of the detector (`detector_flags`), of `split_designator`, of kitchen's designator reading (`kitchen_range`) and of `ChapterVerses::lookup` with `bridge_aware_lookup` (the product default); `--compare-rust` checks the port against the
real functions (the scratch crate of the report runs them on `--emit-fixture`). A reference to verse N in STET and Passages is the integer N (`doc_stet::refs::expand_verses` drops anything else), so "found" means: the lookup of `str(N)` finds a verse.
mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tempfile
import unicodedata
from collections import Counter
from collections.abc import Iterable
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from pathlib import Path

from tw_survey import CATALOG_URL, CONTENT_HOST, LANGUAGES_WITH_CONTENT, PRIMARY_QUERY, clone

USFM_TYPES = ("avd", "ayt", "bpb", "blv", "cuv", "f10", "nav", "reg", "tbi", "ugnt", "uhb", "ulb", "usfm")
MAX_SAMPLES = 3
RLM = "\u200f"
# U+200E LRM, U+200F RLM, U+061C ALM, U+200B-U+200D zero-width space / non-joiner / joiner, U+2060 word joiner, U+FEFF, the embedding / isolate controls
FORMAT_CHARS = frozenset("\u200e\u200f\u061c\u200b\u200c\u200d\u2060\ufeff\u202a\u202b\u202c\u202d\u202e\u2066\u2067\u2068\u2069\u180e\u00ad")

# `source_detect.rs`: VERSE, DESIGNATOR (the detector's own patterns, byte for byte; Python's `\d` and `\s` are Unicode like the regex crate's)
VERSE = re.compile(r"\\v\s*(\d+)([^\s\\]*)")
DESIGNATOR = re.compile(r"^(\d+)(?:[a-c])?(?:[-\u2013\u2014,](\d+)(?:[a-c])?)?$")
# a `\v` marker the detector does not see because no number follows (and `\c` for the chapter number)
MARKER = re.compile(r"\\(?P<m>[cv])(?=[\s\d])(?P<rest>\s*(?P<digits>\d+)?(?P<tail>[^\s\\]*))?")
CHAPTER_NUMBER = re.compile(r"\\c\s+(\d+)")
ID_LINE = re.compile(r"\\id\s+([A-Za-z0-9]{3})")
# class a: the ASCII designator in full, with any number of `-` / `,` continuations (kitchen's VERSE pattern with segment letters a-c)
CLEAN = re.compile(r"^\d+[a-c]?(?:[-,]\d+[a-c]?)*$")


# ---------------------------------------------------------------------------------------------------------------- the port of the current behaviour


def is_alphabetic(c: str) -> bool:
    """Rust's `char::is_alphabetic` is the Alphabetic property; Python has no such test. Letters (L*), letter numbers (Nl) and the combining marks (M*) that stand in words: a superset of `str.isalpha` the
    scan reports separately (`tail-starts-with-mark`) so that a difference to the Rust port is visible."""
    return c.isalpha() or unicodedata.category(c) in ("Nl", "Mn", "Mc")


def detector_flags(digits: str, tail: str) -> bool:
    """`glued_verse_numbers`: the tail (the direction marks LRM, RLM, ALM taken out) starts with a letter, has at least two characters and is not a clean designator."""
    t = "".join(c for c in tail if c not in "\u200f\u200e\u061c")
    if not t or not is_alphabetic(t[0]) or len(t) < 2:
        return False
    return DESIGNATOR.match(digits + t) is None


def split_designator(label: str) -> tuple[str, str]:
    """`usfm.rs::split_designator`: the leading `N` or `N-M` (ASCII digits, ASCII `-`) and the rest. No leading digits: (`""`, label)."""

    def ascii_digits(s: str) -> int:
        n = 0
        while n < len(s) and s[n] in "0123456789":
            n += 1
        return n

    a = ascii_digits(label)
    if a == 0:
        return "", label
    end = a
    if label[a:].startswith("-"):
        b = ascii_digits(label[a + 1 :])
        if b > 0:
            end = a + 1 + b
    return label[:end], label[end:]


def kitchen_range(label: str) -> tuple[int, int] | None:
    """kitchen's `designator::verse` (onion/src/designator.rs): `[1-9][0-9]*` then segment letters (an ASCII letter or ANY non-ASCII scalar except the RLM), then any number of `RLM? [-,] [0-9]+ segment` continuations.
    The hull (lowest, highest number) or None when malformed. Numbers saturate at u32::MAX (not needed here)."""
    i = 0
    n = len(label)

    def number(leading_zero_ok: bool) -> int | None:
        nonlocal i
        j = i
        if j >= n or label[j] not in "0123456789" or (label[j] == "0" and not leading_zero_ok):
            return None
        while j < n and label[j] in "0123456789":
            j += 1
        value = int(label[i:j])
        i = j
        return value

    def segment() -> None:
        nonlocal i
        while i < n:
            c = label[i]
            if ord(c) < 128:
                if not c.isalpha():
                    return
            elif c == RLM:
                return
            i += 1

    first = number(False)
    if first is None:
        return None
    segment()
    last = first
    while i < n:
        if label[i] == RLM:
            i += 1
        if i >= n or label[i] not in "-,":
            return None
        i += 1
        k = number(True)
        if k is None:
            return None
        segment()
        last = max(last, k)
    return first, last


@dataclass(frozen=True)
class Verse:
    """What the model has for one verse: `label` is the raw designator (kitchen's label), `first`/`last` the hull (0, 0 when kitchen calls it malformed)."""

    label: str
    first: int
    last: int


def lookup(verses: Iterable[Verse], key: str, split: bool) -> Verse | None:
    """`ChapterVerses::lookup` with `bridge_aware_lookup` (the product): the last verse whose label is exactly `key`; else the last bridge (`first != last`) that holds the number. `split`: the labels are the display
    split's (`split_designator`), else the raw designators (a narrowed split of the verses the detector does not flag)."""
    vs = list(verses)
    label_of = (lambda v: split_designator(v.label)[0]) if split else (lambda v: v.label)
    for v in reversed(vs):
        if label_of(v) == key:
            return v
    if key.isdigit():
        n = int(key)
        for v in reversed(vs):
            if v.first <= n <= v.last and v.first != v.last:
                return v
    return None


def model_verse(digits: str, tail: str) -> Verse:
    """The verse kitchen's model makes of `\\v <digits><tail>`: its scanner takes a designator only when an ASCII digit starts it (else the verse has no designator: label ``), and the hull is kitchen's (0, 0 when malformed)."""
    if not digits or digits[0] not in "0123456789":
        return Verse("", 0, 0)
    label = digits + tail
    return Verse(label, *(kitchen_range(label) or (0, 0)))


def reference_key(digits: str) -> str:
    """The reference to the verse's number as STET and Passages write it: the integer (`expand_verses` keeps an integer part as an integer: `05` is `5`). `` when the number is not ASCII digits."""
    return str(int(digits)) if digits and digits.isascii() and digits.isdigit() else ""


# ---------------------------------------------------------------------------------------------------------------- the classes


def clean_sub(tail: str) -> str:
    if not tail:
        return "plain"
    if "," in tail:
        return "list"
    if "-" in tail:
        return "range"
    return "segment"


def classify(digits: str, tail: str) -> tuple[str, str]:
    """`(class, sub-class)` of the tail written straight after the number. The order: g (any format character), h for what is no verse number to kitchen (a non-ASCII digit, a leading zero),
    a, then by the skeleton (`number [letters] ( [-,] number [letters] )*`) and what is left after it."""
    if any(c in FORMAT_CHARS for c in tail):
        rest = "".join(c for c in tail if c not in FORMAT_CHARS)
        if not rest:
            return "g", "mark-only"
        if CLEAN.match(digits + rest) and RLM in tail and tail.replace(RLM, "") == rest:
            return "g", "rlm-in-clean-range"
        return "g", "mark+" + classify(digits, rest)[0]
    if not digits.isascii():
        return "h", "non-ascii-digit"
    if digits.startswith("0"):
        return "h", "leading-zero"
    if not tail or CLEAN.match(digits + tail):
        return "a", clean_sub(tail)
    # the skeleton: letters before each `-` / `,` number, and the last letter run with what is left
    s = tail
    lead_letters = ""
    ranged = False
    while True:
        k = 0
        while k < len(s) and is_alphabetic(s[k]):
            k += 1
        letters, after = s[:k], s[k:]
        m = re.match(r"^[-,](\d+)", after)
        if m and m.group(1).isascii():
            if letters and not (len(letters) == 1 and letters in "abc"):
                lead_letters = letters  # `5x-6`: letters that are no segment letter in the middle
            ranged = True
            s = after[m.end() :]
            continue
        break
    end_letters, left = letters, after
    if lead_letters:
        return ("b" if len(lead_letters) == 1 else "c"), "before-separator"
    if left:
        c0 = left[0]
        if end_letters:  # the first thing after the number is a letter: the class is the letters', the rest is a sub-class
            trail = "+trailing"
            if len(end_letters) >= 2:
                return ("d" if ranged else "c"), ("glued-range-word" if ranged else "word") + trail
            return "b", ("range-one-letter" if ranged else "one-letter") + trail
        if c0 in "\u2013\u2014" and re.match(r"^[\u2013\u2014]\d+[a-c]?$", left):
            return "h", "endash-range"
        if c0 in "-,\u2013\u2014":
            return "h", "dangling-separator"
        if c0 in ":.)":
            return "f", {":": "colon", ".": "dot", ")": "close-paren"}[c0]
        if c0.isdigit():
            return "f", "digit-after-letters"
        cat = unicodedata.category(c0)
        if cat[0] in "PS":
            return "e", ("quote" if cat in ("Pi", "Pf") or c0 in "\"'" else "open-bracket" if cat == "Ps" else "close-bracket" if cat == "Pe" else "punct-or-symbol") + ("+range" if ranged else "")
        return "h", "other:" + cat
    # only letters left
    if ranged:
        if len(end_letters) >= 2:
            return "d", "glued-range-word"
        return "b", "range-one-letter"
    if len(end_letters) >= 2:
        return "c", "word"
    return "b", "one-letter"


def one_letter_hint(tail: str, sibling: bool) -> str:
    """What the neighbours say about a single letter after the number: a sibling `Nb` / `Na` in the chapter says segment letter; an upper-case letter says a word (`5I`, `5A`); else unknown."""
    if sibling:
        return "sibling-letter"
    if tail.isupper():
        return "upper-case"
    if tail in ("a", "b", "c"):
        return "lone-abc"
    return "lone-other"


# ---------------------------------------------------------------------------------------------------------------- the fixture (one case per class and sub-class)

FIXTURE_CASES: list[tuple[str, str, str, str]] = [
    # (id, the text after `\\v ` in the fixture, class, sub-class); a case may hold more verses (`\n\\v ...`): the first is the one that is classified
    ("a-plain", "5 Text more.", "a", "plain"),
    ("a-seg-a", "5a Text more.", "a", "segment"),
    ("a-seg-c", "5c Text more.", "a", "segment"),
    ("a-seg-pair", "5a First part.\n\\v 5b Second part.", "a", "segment"),
    ("a-range", "5-6 Text more.", "a", "range"),
    ("a-list", "5,6 Text more.", "a", "list"),
    ("a-seg-range", "5a-6b Text more.", "a", "range"),
    ("a-multi", "5-6,8-9 Text more.", "a", "list"),
    ("b-d", "5d Text more.", "b", "one-letter"),
    ("b-upper-I", "5I went home.", "b", "one-letter"),
    ("b-upper-A", "5A went home.", "b", "one-letter"),
    ("b-eth", "5\u0189 went home.", "b", "one-letter"),
    ("b-range", "5-6d Text more.", "b", "range-one-letter"),
    ("c-the", "7The seventh verse.", "c", "word"),
    ("c-eth", "14\u0189eka word more.", "c", "word"),
    ("c-ab", "5ab Text more.", "c", "word"),
    ("d-eth", "10-11\u0190word Text more.", "d", "glued-range-word"),
    ("d-word", "10-11Word Text more.", "d", "glued-range-word"),
    ("d-list", "5,6Word Text more.", "d", "glued-range-word"),
    ("d-seg", "5a-6Word Text more.", "d", "glued-range-word"),
    ("e-dq", '2"Text more words."', "e", "quote"),
    ("e-paren", "3(Text more words.)", "e", "open-bracket"),
    ("e-lq", "4\u201cText more words.\u201d", "e", "quote"),
    ("e-guil", "5\u00abText more words.\u00bb", "e", "quote"),
    ("e-star", "6*Text more words.", "e", "punct-or-symbol"),
    ("e-range", '5-6"Text more words."', "e", "quote+range"),
    ("f-colon", "3:4 Text more.", "f", "colon"),
    ("f-dot", "5. Text more.", "f", "dot"),
    ("f-dot-glued", "5.Text more words.", "f", "dot"),
    ("f-paren", "5) Text more.", "f", "close-paren"),
    ("b-letter-dot", "5a. Text more.", "b", "one-letter+trailing"),
    ("c-word-quote", '10Mashed" Text more.', "c", "word+trailing"),
    ("g-rlm-after", "5\u200f Text more.", "g", "mark-only"),
    ("g-rlm-range", "5\u200f-6 Text more.", "g", "rlm-in-clean-range"),
    ("g-zwsp-glued", "5\u200bText more words.", "g", "mark+c"),
    ("g-zwsp-only", "5\u200b Text more.", "g", "mark-only"),
    ("g-lead-rlm", "\u200f7 Text more.", "g", "no-number"),
    ("h-dash", "5\u20136 Text more.", "h", "endash-range"),
    ("h-dangling", "5- Text more.", "h", "dangling-separator"),
    ("h-zero", "05 Text more.", "h", "leading-zero"),
    ("h-arabic-digit", "\u0663 Text more.", "h", "non-ascii-digit"),
    ("h-nonum", "Then He said.", "h", "no-number"),
]


def classify_marker(raw_after_v: str) -> tuple[str, str]:
    """The class of a `\\v` marker given the text after `\\v` up to the end of its line (the fixture cases): the way `scan_text` reads it."""
    m = re.match(r"\s*(\d+)([^\s\\]*)", raw_after_v)
    if not m:
        return ("g", "no-number") if raw_after_v.lstrip()[:1] in FORMAT_CHARS else ("h", "no-number")
    return classify(m.group(1), m.group(2))


def emit_fixture() -> str:
    """A USFM book, one case per chapter: `\\v 1` first (so that no case is the first verse and no ordering finding comes from the filler), then the case."""
    lines = ["\\id JUD fixture", "\\h Jude"]
    for i, (_, text, _, _) in enumerate(FIXTURE_CASES, start=1):
        lines += [f"\\c {i}", "\\p", "\\v 1 Filler verse.", f"\\v {text}"]
    return "\n".join(lines) + "\n"


def self_test() -> list[str]:
    bad: list[str] = []
    for cid, text, cls, sub in FIXTURE_CASES:
        got = classify_marker(text)
        if got != (cls, sub):
            bad.append(f"{cid}: expected {(cls, sub)}, got {got}")
    return bad


def compare_rust(path: Path) -> list[str]:
    """The Rust run (`verse-scan-rs`, one JSON line per verse, chapter = case number) against the port: the verse's label, the detector's decision, the label and text of the split, the hull, and the lookups of the
    current and of the narrowed split (a reference to the verse's number finds a verse, and which)."""
    rows: dict[int, dict[str, object]] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        row = json.loads(line)
        if isinstance(row, dict) and row.get("index") == 1 and isinstance(row.get("chapter"), int):
            rows[row["chapter"]] = row
    bad: list[str] = []

    def found(row: dict[str, object], key: str) -> str | None:
        got = row.get(key)
        return str(got.get("label")) if isinstance(got, dict) else None

    for i, (cid, text, _, _) in enumerate(FIXTURE_CASES, start=1):
        row = rows.get(i)
        if row is None:
            bad.append(f"{cid}: the Rust model has no second verse in chapter {i}")
            continue
        first_line = text.split("\n")[0]
        m = VERSE.match("\\v " + first_line)
        digits, tail = (m.group(1), m.group(2)) if m else ("", "")
        mv = model_verse(digits, tail)
        want_flag = bool(m) and bool(digits) and mv.label != "" and detector_flags(digits, tail)
        label_doc, rest = split_designator(mv.label)
        verses = [Verse("1", 1, 1), mv]
        key = reference_key(digits)
        cur = lookup(verses, key, True) if key else None
        nar = lookup(verses, key, False) if key and not want_flag else cur
        checks: list[tuple[str, object, object]] = [
            ("label", mv.label, row.get("label")),
            ("detector flags", want_flag, row.get("detector_flags_chapter")),
            ("label_doc", label_doc, row.get("label_doc")),
            ("glued flag (rest not empty)", bool(rest), row.get("glued_flag")),
            ("hull", [mv.first, mv.last], [row.get("first"), row.get("last")]),
            ("current split: a reference to the number finds", None if cur is None else cur.label, found(row, "lookup_current_by_number")),
            ("narrowed split: a reference to the number finds", None if nar is None else nar.label, found(row, "lookup_narrowed_by_number")),
        ]
        # the lookup returns the label of the verse as the split makes it: the port's `Verse.label` is the raw one, so compare through the split where the split applies
        for what, want, got in checks:
            if what.startswith("current split") and want is not None:
                want = split_designator(str(want))[0]
            if what.startswith("narrowed split") and want is not None and want_flag:
                want = split_designator(str(want))[0]
            if want != got:
                bad.append(f"{cid} ({first_line!r}): {what}: port {want!r}, rust {got!r}")
    return bad


# ---------------------------------------------------------------------------------------------------------------- scanning real text


def visible(s: str) -> str:
    """A sample as plain text: a line break is `⏎`, an invisible or control character is `<U+XXXX>`."""
    out: list[str] = []
    for c in s:
        if c in "\r\n":
            out.append("\u23ce")
        elif c in FORMAT_CHARS or unicodedata.category(c) in ("Cc", "Cf", "Co", "Cs", "Cn", "Zs", "Zl", "Zp") and c != " ":
            out.append(f"<U+{ord(c):04X}>")
        else:
            out.append(c)
    return "".join(out)


@dataclass
class Tally:
    """Counts of one key (class or class/sub-class) in one scope (a language or everything)."""

    verses: int = 0
    books: set[str] = field(default_factory=set)
    repos: set[str] = field(default_factory=set)
    detector_flags: int = 0
    kitchen_flags: int = 0  # kitchen's own lint reports it (`designator-malformed`, or `verse-without-designator` for a number kitchen does not take)
    split_changes: int = 0  # the split moves something into the text (the rest is not empty)
    silent_split: int = 0  # the split moves something into the text and neither the detector nor kitchen reports anything
    silent_lost: int = 0  # silent, and a narrowed split would lose the verse
    found_now: int = 0  # a reference to the verse's number finds a verse with the current split
    found_narrowed: int = 0  # ... when the verses the detector does not flag keep their raw designator
    lost: int = 0  # found now, not found narrowed: the verse's text would be an empty cell and a `verse_missing` warning
    shadowed_now: int = 0  # the reference finds ANOTHER verse (a later verse with the same label wins: `4a` / `4b`)
    word_hidden: int = 0  # found narrowed, but the written-together text (the rest) is not in the verse text any more (it stays in the label only)
    txt_verses: int = 0  # of `verses`, those read from `.txt` chunk files (the Writer layout; the product stitches them first)
    tails: Counter[str] = field(default_factory=Counter)  # what stood straight after the number, cut at 8 characters
    samples: list[dict[str, str]] = field(default_factory=list)


@dataclass
class Scope:
    """Everything one language (or the whole run) has: tallies by class, by `class/sub`, the verses seen and the repositories."""

    verses: int = 0
    books: set[str] = field(default_factory=set)
    repos: set[str] = field(default_factory=set)
    by_class: dict[str, Tally] = field(default_factory=dict)
    by_sub: dict[str, Tally] = field(default_factory=dict)
    hints: Counter[str] = field(default_factory=Counter)
    by_type: Counter[str] = field(default_factory=Counter)

    def tally(self, cls: str, sub: str) -> tuple[Tally, Tally]:
        return self.by_class.setdefault(cls, Tally()), self.by_sub.setdefault(f"{cls}/{sub}", Tally())


@dataclass
class Token:
    chapter: int
    verse_in_chapter: int
    digits: str
    tail: str
    at: int
    raw: str
    cls: str
    sub: str


def scan_text(text: str) -> list[Token]:
    """Every `\\v` marker of one book's text with its class (chapter by the last `\\c`; a `\\v` with no number is class h/no-number or g/no-number)."""
    tokens: list[Token] = []
    chapter = 0
    per_chapter = 0
    for m in MARKER.finditer(text):
        if m.group("m") == "c":
            cm = CHAPTER_NUMBER.match(text, m.start())
            chapter = int(cm.group(1)) if cm and cm.group(1).isascii() else chapter
            per_chapter = 0
            continue
        per_chapter += 1
        digits, tail = m.group("digits"), m.group("tail") or ""
        raw = text[m.start() : m.start() + 30]
        if digits is None:
            cls, sub = classify_marker(text[m.start() + 2 : m.start() + 40].split("\n")[0])
            tokens.append(Token(chapter, per_chapter, "", tail, m.start(), raw, cls, sub))
            continue
        cls, sub = classify(digits, tail)
        tokens.append(Token(chapter, per_chapter, digits, tail, m.start(), raw, cls, sub))
    return tokens


def book_code(text: str, fallback: str) -> str:
    m = ID_LINE.search(text)
    return m.group(1).upper() if m else fallback


def account(scope: Scope, resource: str, rtype: str, book: str, tokens: list[Token], layout: str = ".usfm") -> None:
    """Put one book's tokens into a scope: the tallies, the samples, and for each verse what a reference to its number finds with the current split and with a narrowed split (the verses the detector does not flag keep their
    raw designator)."""
    by_chapter: dict[int, list[Token]] = {}
    for t in tokens:
        by_chapter.setdefault(t.chapter, []).append(t)
    scope.books.add(f"{resource}/{book}")
    scope.repos.add(resource)
    for chapter, toks in by_chapter.items():
        verses = [model_verse(t.digits, t.tail) for t in toks]
        # the narrowed split: a verse the detector flags is split as now, the others keep the raw designator (`flagged[i]` decides per verse, the lookup of a mixed chapter needs both labels)
        flagged = [bool(t.digits) and v.label != "" and detector_flags(t.digits, t.tail) for t, v in zip(toks, verses, strict=True)]
        letters: dict[str, set[str]] = {}
        for t in toks:
            if t.digits and len(t.tail) == 1 and t.tail.isalpha():
                letters.setdefault(t.digits, set()).add(t.tail)
        for i, (t, v) in enumerate(zip(toks, verses, strict=True)):
            scope.verses += 1
            scope.by_type[rtype] += 1
            key = reference_key(t.digits)
            _, rest = split_designator(v.label)
            now = lookup(verses, key, True) if key else None
            # narrowed labels: flagged verses split, the others whole
            nar_labels = [Verse(split_designator(x.label)[0], x.first, x.last) if f else x for x, f in zip(verses, flagged, strict=True)]
            nar = lookup_labels(nar_labels, key) if key else None
            found_now, found_nar = now is not None, nar is not None
            kitchen_flag = v.label == "" or (v.first, v.last) == (0, 0)  # `verse-without-designator` / `designator-malformed`
            shadowed = found_now and now is not v
            hidden = found_nar and bool(rest) and not flagged[i]
            for tl in scope_tallies(scope, t.cls, t.sub):
                tl.verses += 1
                tl.txt_verses += layout == ".txt"
                tl.tails[visible(t.tail[:8])] += 1
                tl.books.add(f"{resource}/{book}")
                tl.repos.add(resource)
                tl.detector_flags += flagged[i]
                tl.kitchen_flags += kitchen_flag
                tl.split_changes += bool(rest)
                tl.silent_split += bool(rest) and not flagged[i] and not kitchen_flag
                tl.silent_lost += found_now and not found_nar and not flagged[i] and not kitchen_flag
                tl.found_now += found_now
                tl.found_narrowed += found_nar
                tl.lost += found_now and not found_nar
                tl.shadowed_now += shadowed
                tl.word_hidden += hidden
                if len(tl.samples) < MAX_SAMPLES:
                    tl.samples.append({"resource": resource, "book": book, "at": f"{chapter}:{t.verse_in_chapter}" if layout == ".usfm" else f"verse #{t.verse_in_chapter} of the file", "raw": visible(t.raw)})
            if t.digits and t.tail and (t.cls == "b" or (t.cls == "a" and t.sub == "segment")) and len(t.tail) == 1:
                sibling = bool(letters.get(t.digits, set()) - {t.tail})
                scope.hints[f"{t.cls}/{one_letter_hint(t.tail, sibling)}"] += 1
            if t.digits and flagged[i] and len(t.tail) >= 2 and all(ch in "abc" for ch in t.tail):
                scope.hints["detector flags a tail made only of the segment letters a-c (a false-positive candidate: a double segment such as `5ab`)"] += 1
            if t.tail and unicodedata.category(t.tail[0]) in ("Mn", "Mc"):
                scope.hints["port-uncertain: the tail starts with a combining mark (the detector's `is_alphabetic` is the Alphabetic property)"] += 1


def scope_tallies(scope: Scope, cls: str, sub: str) -> tuple[Tally, Tally]:
    return scope.tally(cls, sub)


def lookup_labels(verses: list[Verse], key: str) -> Verse | None:
    """`lookup` over labels that are already final."""
    for v in reversed(verses):
        if v.label == key:
            return v
    n = int(key)
    for v in reversed(verses):
        if v.first <= n <= v.last and v.first != v.last:
            return v
    return None


# ---------------------------------------------------------------------------------------------------------------- the catalogue


def catalog_rows(answer: object, types: tuple[str, ...]) -> list[tuple[str, str, str]]:
    """`(language code, resource type, repository URL)` of every row of a catalogue answer (`data.git_repo[]`) whose resource type is one of `types`."""
    if not isinstance(answer, dict) or not isinstance(answer.get("data"), dict):
        raise ValueError("the catalogue answer has no `data`")
    rows = answer["data"].get("git_repo")
    if not isinstance(rows, list):
        raise ValueError("the catalogue answer has no `data.git_repo` list")
    out: set[tuple[str, str, str]] = set()
    for row in rows:
        content = row.get("content") if isinstance(row, dict) else None
        language = content.get("language") if isinstance(content, dict) else None
        if not (isinstance(row, dict) and isinstance(content, dict) and isinstance(language, dict)):
            continue
        url, kind, code = row.get("repo_url"), content.get("resource_type"), language.get("ietf_code")
        if isinstance(kind, str) and kind in types and isinstance(url, str) and isinstance(code, str) and url and code:
            out.add((code, kind, url))
    return sorted(out)


def fetch_catalog(types: tuple[str, ...]) -> list[tuple[str, str, str]]:
    """The live Primary catalogue (curl: the API's front door refuses Python's default client; the two header values come from the environment or are the platform's defaults)."""
    import os

    agent = os.environ.get("USER_AGENT_STR") or "wa-doc"
    xrw = os.environ.get("X_REQUESTED_WITH_VALUE") or "WA-Tool-Doc"
    done = subprocess.run(
        ["curl", "-sS", "--fail", "-m", "180", "-A", agent, "-H", f"X-Requested-With: {xrw}", "-H", "content-type: application/json", "--data", json.dumps({"query": PRIMARY_QUERY}), CATALOG_URL],
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode != 0:
        raise OSError(f"curl failed ({done.returncode}): {done.stderr.strip()[:200]}")
    return catalog_rows(json.loads(done.stdout), types)


def languages_with_content(path: Path, types: tuple[str, ...]) -> list[tuple[str, str, str]]:
    """The fallback when the API cannot be asked: every language that has content, with the repository names the catalogue's rows usually have (`<lang>_<type>`); a repository that is not there is reported as not reached
    (a per-book `reg` repository, `<lang>_<book>_text_reg`, cannot be guessed, so the fallback undercounts `reg`)."""
    raw: object = json.loads(path.read_text(encoding="utf-8"))
    listed = raw.get("languages") if isinstance(raw, dict) else raw
    codes = [c for c in listed if isinstance(c, str)] if isinstance(listed, list) else []
    return sorted({(c, t, f"{CONTENT_HOST}/{c}_{t}") for c in codes for t in types})


# ---------------------------------------------------------------------------------------------------------------- one repository


@dataclass
class RepoScan:
    lang: str
    rtype: str
    url: str
    status: str = "ok"  # `ok`, `not reached`, `no usfm`
    note: str = ""
    layout: str = ".usfm"  # `.usfm` or `.txt` (the Writer layout the product stitches first)
    files: int = 0
    undecodable: int = 0
    bom: int = 0
    scope: Scope = field(default_factory=Scope)


def usfm_files(root: Path) -> tuple[str, list[Path]]:
    """`find_usfm_files`: `**/*.usfm`, else `**/*.txt` (never `title.txt`), else one level down."""
    files = sorted(p for p in root.glob("**/*.usfm") if ".git" not in p.parts)
    if files:
        return ".usfm", files
    txt = sorted(p for p in root.glob("**/*.txt") if ".git" not in p.parts and p.name != "title.txt")
    return ".txt", txt


def scan_dir(lang: str, rtype: str, url: str, root: Path) -> RepoScan:
    r = RepoScan(lang=lang, rtype=rtype, url=url)
    r.layout, files = usfm_files(root)
    if not files:
        r.status = "no usfm"
        return r
    resource = url.rstrip("/").rsplit("/", 1)[-1]
    for f in files:
        r.files += 1
        data = f.read_bytes()
        try:
            text = data.decode("utf-8")
        except UnicodeDecodeError:
            r.undecodable += 1
            text = data.decode("utf-8", errors="replace")
        if text.startswith("\ufeff"):
            r.bom += 1
        tokens = scan_text(text)
        if tokens:
            # a `.txt` chunk file is named by its path (`<book>/<chapter>/<chunk>.txt`): the chapter is not in the chunk, so the sample's place is the file and the verse's number among the chunk's verses
            label = book_code(text, f.stem) if r.layout == ".usfm" else str(f.relative_to(root))
            account(r.scope, resource, rtype, label, tokens, r.layout)
    return r


def scan_remote(lang: str, rtype: str, url: str, work: Path) -> RepoScan:
    dest = work / f"{lang}__{rtype}__{url.rstrip('/').rsplit('/', 1)[-1]}"
    try:
        problem = clone(url, dest)
    except (subprocess.TimeoutExpired, OSError) as e:
        problem = f"{type(e).__name__}: {e}"[:160]
    if problem:
        return RepoScan(lang=lang, rtype=rtype, url=url, status="not reached", note=problem)
    return scan_dir(lang, rtype, url, dest)


# ---------------------------------------------------------------------------------------------------------------- the report

CLASS_TITLES = {
    "a": "a  nothing / clean designator",
    "b": "b  one other letter (a segment letter or a one-letter word)",
    "c": "c  two or more letters",
    "d": "d  glued range or list",
    "e": "e  punctuation, quote or bracket",
    "f": "f  colon, dot, closing paren, digit after letters",
    "g": "g  direction mark / zero-width / format character",
    "h": "h  anything else",
}


def merge(into: Scope, other: Scope) -> None:
    into.verses += other.verses
    into.books |= other.books
    into.repos |= other.repos
    into.hints.update(other.hints)
    into.by_type.update(other.by_type)
    for src, dst in ((other.by_class, into.by_class), (other.by_sub, into.by_sub)):
        for k, t in src.items():
            d = dst.setdefault(k, Tally())
            d.verses += t.verses
            d.txt_verses += t.txt_verses
            d.tails.update(t.tails)
            d.books |= t.books
            d.repos |= t.repos
            d.detector_flags += t.detector_flags
            d.kitchen_flags += t.kitchen_flags
            d.split_changes += t.split_changes
            d.silent_split += t.silent_split
            d.silent_lost += t.silent_lost
            d.found_now += t.found_now
            d.found_narrowed += t.found_narrowed
            d.lost += t.lost
            d.shadowed_now += t.shadowed_now
            d.word_hidden += t.word_hidden
            for s in t.samples:
                if len(d.samples) < MAX_SAMPLES:
                    d.samples.append(s)


def render(repos: list[RepoScan], total: Scope, per_lang: dict[str, Scope], source: str) -> str:
    reached = [r for r in repos if r.status == "ok"]
    out = [
        "# Verse designator scan",
        "",
        f"{len(repos)} repositories ({source}); {len(reached)} read, {sum(1 for r in repos if r.status == 'not reached')} not reached, {sum(1 for r in repos if r.status == 'no usfm')} with no USFM file; "
        f"{total.verses:,} `\\v` markers in {len(total.books):,} books of {len(per_lang)} languages. Files that are `.txt` (the Writer layout): {sum(r.files for r in reached if r.layout == '.txt')}.",
        "",
        "## Per class (all languages)",
        "",
        "| class | verses | books | repositories | languages | detector flags | kitchen flags | split moves text | silent split | found now | found narrowed | lost | lost, no finding | shadowed now | word hidden narrowed |",
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for k in sorted(CLASS_TITLES):
        t = total.by_class.get(k, Tally())
        langs = sorted(lang for lang, s in per_lang.items() if k in s.by_class)
        out.append(
            f"| {CLASS_TITLES[k]} | {t.verses:,} | {len(t.books):,} | {len(t.repos):,} | {len(langs)} | {t.detector_flags:,} | {t.kitchen_flags:,} | {t.split_changes:,} | {t.silent_split:,} | {t.found_now:,} | {t.found_narrowed:,} | {t.lost:,} | {t.silent_lost:,} | {t.shadowed_now:,} | {t.word_hidden:,} |"
        )
    out += ["", "## Per sub-class (all languages)", "", "| class/sub | verses | books | languages | detector flags | kitchen flags | split moves text | silent split | found now | found narrowed | lost | lost, no finding | shadowed now | word hidden | in .txt chunks | top tails | languages (verses) | samples |", "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|---|"]
    for k in sorted(total.by_sub):
        t = total.by_sub[k]
        lv = sorted(((lang, sc.by_sub[k].verses) for lang, sc in per_lang.items() if k in sc.by_sub), key=lambda x: -x[1])
        shown = ", ".join(f"{lang} {n:,}" for lang, n in lv[:12]) + (" ..." if len(lv) > 12 else "")
        samples = "; ".join(f"`{x['resource']} {x['book']} {x['at']} {x['raw']}`" for x in t.samples)
        out.append(
            f"| {k} | {t.verses:,} | {len(t.books):,} | {len(lv)} | {t.detector_flags:,} | {t.kitchen_flags:,} | {t.split_changes:,} | {t.silent_split:,} | {t.found_now:,} | {t.found_narrowed:,} | {t.lost:,} | {t.silent_lost:,} | {t.shadowed_now:,} | {t.word_hidden:,} | {t.txt_verses:,} | {", ".join(f"`{x}` {n:,}" for x, n in t.tails.most_common(6))} | {shown} | {samples} |"
        )
    out += ["", "## One letter after the number: what the neighbours say", ""]
    for k, n in sorted(total.hints.items()):
        out.append(f"* {k}: {n:,}")
    out += ["", "## Per language and class (verses)", "", "| language | verses | " + " | ".join(sorted(CLASS_TITLES)) + " |", "|---|---:|" + "---:|" * len(CLASS_TITLES)]
    for lang in sorted(per_lang):
        s = per_lang[lang]
        out.append(f"| {lang} | {s.verses:,} | " + " | ".join(f"{s.by_class[k].verses:,}" if k in s.by_class else "" for k in sorted(CLASS_TITLES)) + " |")
    out += ["", "## Not reached / no USFM", ""]
    bad = [r for r in repos if r.status != "ok"]
    out += [f"* {r.lang} {r.rtype} {r.url}: {r.status} {r.note}" for r in bad] or ["none"]
    return "\n".join(out) + "\n"


def tally_json(t: Tally) -> dict[str, object]:
    return {
        "verses": t.verses,
        "verses_in_txt_chunks": t.txt_verses,
        "top_tails": dict(t.tails.most_common(25)),
        "books": len(t.books),
        "repositories": len(t.repos),
        "detector_flags": t.detector_flags,
        "kitchen_flags": t.kitchen_flags,
        "split_moves_text": t.split_changes,
        "silent_split": t.silent_split,
        "silent_lost": t.silent_lost,
        "found_now": t.found_now,
        "found_narrowed": t.found_narrowed,
        "lost_by_narrowing": t.lost,
        "shadowed_now": t.shadowed_now,
        "word_hidden_by_narrowing": t.word_hidden,
        "samples": t.samples,
    }


def scope_json(s: Scope) -> dict[str, object]:
    return {
        "verses": s.verses,
        "books": len(s.books),
        "repositories": len(s.repos),
        "by_resource_type": dict(s.by_type),
        "classes": {k: tally_json(t) for k, t in sorted(s.by_class.items())},
        "subclasses": {k: tally_json(t) for k, t in sorted(s.by_sub.items())},
        "one_letter_hints": dict(s.hints),
    }


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").split("\n")[0])
    ap.add_argument("--out", type=Path)
    ap.add_argument("--catalog-json", type=Path, help="a saved answer of the catalogue (the Primary query) instead of asking the API")
    ap.add_argument("--languages-json", type=Path, help="the list of languages with content (default: the committed one) when the API cannot be asked")
    ap.add_argument("--from-dir", type=Path, help="read DIR/<language>/ (any layout under it) instead of cloning: one directory per language, the type taken from the directory name `<language>_<type>`")
    ap.add_argument("--workers", type=int, default=4, help="clones at a time (default 4: this is somebody else's server)")
    ap.add_argument("--types", default=",".join(USFM_TYPES), help="resource types to read (default: every type the product reads as USFM)")
    ap.add_argument("--languages", default="", help="only these languages (comma list)")
    ap.add_argument("--max-languages", type=int, default=0, help="only the first N rows (0: all)")
    ap.add_argument("--emit-fixture", type=Path, help="write the fixture USFM the Rust side runs and exit")
    ap.add_argument("--compare-rust", type=Path, help="compare the Rust run (JSON lines) of the fixture with this script's port and exit")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args(argv)
    if a.self_test:
        bad = self_test()
        print("\n".join(bad) if bad else f"self-test: {len(FIXTURE_CASES)} fixture cases classified as expected")
        return 1 if bad else 0
    if a.emit_fixture is not None:
        a.emit_fixture.write_text(emit_fixture(), encoding="utf-8")
        print(f"wrote {a.emit_fixture} ({len(FIXTURE_CASES)} cases)")
        return 0
    if a.compare_rust is not None:
        bad = compare_rust(a.compare_rust)
        print("\n".join(bad) if bad else f"the port agrees with the Rust run on all {len(FIXTURE_CASES)} fixture cases")
        return 1 if bad else 0
    if a.out is None:
        ap.error("--out is required")
    out: Path = a.out
    out.mkdir(parents=True, exist_ok=True)
    types = tuple(t for t in a.types.split(",") if t)

    source = "the catalogue, `Primary` rows with a USFM resource type"
    if a.from_dir is not None:
        rows = sorted((p.name.rsplit("_", 1)[0], p.name.rsplit("_", 1)[-1], f"{CONTENT_HOST}/{p.name}") for p in a.from_dir.iterdir() if p.is_dir())
        source = f"the directories of {a.from_dir}"
    elif a.catalog_json is not None:
        rows = catalog_rows(json.loads(a.catalog_json.read_text(encoding="utf-8")), types)
        source = f"a saved answer of the catalogue ({a.catalog_json.name})"
    else:
        try:
            rows = fetch_catalog(types)
        except (OSError, ValueError) as e:
            print(f"the catalogue cannot be asked ({e}); falling back to the languages that have content, repositories `<lang>_<type>`", flush=True)
            rows = languages_with_content(a.languages_json or LANGUAGES_WITH_CONTENT, types)
            source = "the list of languages with content, repositories named `<lang>_<type>` (the catalogue could not be asked)"
    if a.languages:
        wanted = {x for x in a.languages.split(",") if x}
        rows = [r for r in rows if r[0] in wanted]
    if a.max_languages:
        rows = rows[: a.max_languages]
    print(f"{len(rows)} repositories", flush=True)

    with tempfile.TemporaryDirectory(prefix="verse-scan-") as tmp:
        work = Path(tmp)

        def one(row: tuple[str, str, str]) -> RepoScan:
            lang, rtype, url = row
            r = scan_dir(lang, rtype, url, a.from_dir / f"{lang}_{rtype}") if a.from_dir is not None else scan_remote(lang, rtype, url, work)
            print(f"  {lang} {rtype} {url.rsplit('/', 1)[-1]}: {r.status} ({r.files} files, {r.scope.verses} verses)", flush=True)
            if a.from_dir is None:
                subprocess.run(["rm", "-rf", str(work / f"{lang}__{rtype}__{url.rstrip('/').rsplit('/', 1)[-1]}")], check=False)
            return r

        with ThreadPoolExecutor(max_workers=max(1, a.workers)) as pool:
            repos = list(pool.map(one, rows))
    total = Scope()
    per_lang: dict[str, Scope] = {}
    for r in repos:
        merge(total, r.scope)
        merge(per_lang.setdefault(r.lang, Scope()), r.scope)
    per_lang = {k: v for k, v in per_lang.items() if v.verses}
    text = render(repos, total, per_lang, source)
    (out / "verse-designator-scan.md").write_text(text, encoding="utf-8")
    (out / "verse-designator-scan.json").write_text(
        json.dumps(
            {
                "total": scope_json(total),
                "languages": {k: scope_json(v) for k, v in sorted(per_lang.items())},
                "repositories": [
                    {"language": r.lang, "type": r.rtype, "url": r.url, "status": r.status, "note": r.note, "layout": r.layout, "files": r.files, "undecodable": r.undecodable, "bom": r.bom, "verses": r.scope.verses}
                    for r in repos
                ],
            },
            ensure_ascii=False,
            indent=1,
        )
        + "\n",
        encoding="utf-8",
    )
    print(text)
    if not any(r.status == "ok" for r in repos):
        print("FAIL: no repository was reached")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
