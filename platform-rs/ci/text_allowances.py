"""The named text allowances of the Passages and STET comparisons with DOC's Python: where the product's text differs from Python's on purpose.

The product's default (the captain's call: the platform never drops, reorders, glues together or inserts source text) switches the text-affecting flags of Passages
(`middle_chapters`, `headings_apart`, `tight_word_markup`, `tight_notes`, `numeric_verse_sort`) and of STET (`accumulate_verses`, `spaced_flat_text`, `headings_apart`,
`tight_word_markup`, `tight_notes`, `lenient_verse_grammar`) ON; Python has them all off. The comparison jobs that need Python's text pin `DOC_PASSAGES_MODE=as_built` /
`DOC_STET_MODE=as_built` and allow nothing here. A run that compares the **product default** with Python passes `--text-allowances`, and then exactly the allowances below
apply, each named, each with its reason, each counted (cells, not documents):

* `text-white-space`: a cell whose text is Python's once white space is set aside (`tight_word_markup`: `nôtre :` against `nôtre:`; `tight_notes`: `Pai .` against `Pai.`;
  `spaced_flat_text`: STET's paragraphs run together against separated);
* `text-headings-apart`: Python's cell has text the Rust cell does not (`headings_apart`: the section headings that follow a verse are printed inside it by Python); the
  Rust cell may only have **less**: any text the Rust side has and Python's lacks is not this allowance;
* `text-middle-chapters`: the Rust cell has text Python's lacks, in a cell whose reference crosses chapters (`middle_chapters`: Python skips the chapters between);
* `text-bridge-under-member`: the Rust cell has text Python's lacks and the extra text names a bridge (`19-20`): the bridge's text under a member verse with its note
  (`bridge_text_under_each_member`, `bridge_aware_lookup`: Python leaves the cell empty);
* `text-more-verses`: the Rust cell has text Python's lacks in a cell that is neither of the two above (STET `accumulate_verses`: Python prints only the last verse of a range;
  `lenient_verse_grammar`: Python leaves the cell empty for ` 5` or `05`); only in a run that allows it (STET);
* `text-book-name-as-written`: a cell whose text is Python's but for the letters' case (and white space): a book name is shown as the source writes it, Python's normaliser lower-cases it (`Youê`, `youê`);
* `text-row-planning`: a row with a cell that differs by one of the above is planned on its own text (`cantSplit`, `pageBreakBefore`): its row properties are Python's.

The four **reading** flags of STET (`badge_counts_references`, `localize_any_tail`, `skip_suspect_rows`, `heading_separator`; on in the product default since the captain's call of
2026-12-10) have one named allowance each, narrower than the ones above, and they apply only in a STET run (`STET_READING`; a Passages run never allows them):

* `stet-badge-counts-references` (S2): a reference cell whose text is Python's but for the occurrence badge `(i/n)`: the badge counts references on both sides and a note marker is not
  part of a reference's identity (Python counts a range's verses, and `X` and `X (*)` separately); the name and the passage in the cell are Python's;
* `stet-note-marker-book-name` (S5): a reference cell whose passage and badge are Python's and whose book name differs: a range, a list or a note marker of one to three stars after the
  passage has the language's book name (Python keeps the source file's name for it); only in a row whose reference has such a tail, so a name that differs next to a plain `John 3:16` is
  not explained;
* `stet-heading-words` (S21): a word's heading that is Python's once commas and white space are set aside (`love, loved` for `loveloved` and for `love,loved (G25)`): only separators differ;
* `stet-empty-row-skipped` (S7): the heading with no word and the table with only its header row that Python makes of a completely empty row of the source table are not in the Rust
  document (the row is skipped and the findings file says so); a Rust document that has such a heading itself explains nothing.

The **verse number** flags (captain 2026-12-12: `verse_numbers_shown` of STET, `verse_label_as_written`, `segments_together`, `bridge_printed_once`, `cross_chapter_number`, `missing_verse_note`,
`notes_own_line`; on in the product default, off in Python) have three named allowances, which apply in a STET run and in a Passages run:

* `verse-number-shown`: the Rust cell has, between the passage's words, a verse number Python's lacks (a STET cell has the number of each verse it prints: `16`, `4a`, `5-6`; a Passages
  cell has `4:1` at the first verse of a new chapter) or a segment's text Python's cell did not have (`segments_together`: `4a` and `4b` both; Python prints one of them);
  only text that is a label (digits, with letters, a dash, a comma or a colon in it) counts as inserted here, and the text of a segment only in a cell that prints both (`4a` and `4b`);
* `verse-missing-note`: the Rust cell has, in place of the verse Python's cell lacks, the quiet note of the reader's language (`not in this Bible`, the catalog's
  `common_verse_missing_note` in English and in the drafted languages);
* `verse-bridge-printed-once`: Python's cell has a bridge's text more than once (under each member verse asked) and the Rust cell prints it once under the bridge's own label
  (`bridge_printed_once`): the characters Python has and the Rust cell lacks are a copy of text the Rust cell has;

and the note of a bridge or a missing verse moved to its own line (`notes_own_line`) changes only the paragraphs of the cell, so the cell's text is Python's once white space is set
aside (`text-white-space`).

The **note language** flag (captain 2026-12-12: `note_language_in_context`, Passages and STET; on in the product default, off in Python) has one named allowance, `note-language-in-context`: the
Rust cell has the note of a bridge in the words of the language of its column where Python's cell has the words of the source language in both columns of a STET document (Python writes
`Texto de los versículos unidos 5-6.` in an English target column of a Spanish source). The sentence is a known wording of the catalog's `common_bridge_note` (English and every drafted
language) on both sides and its label (`5-6`) is the same; everything else in the cell is compared as before. The other notes of the flag (the line of a passage with no text, the notice for
a language with no verse text, the note of a missing verse) are English or the allowances above's own text in a run of the comparison (`DOC_L10N_APPROVAL=required`), and are not in Python.

A cell is explained by these or it is not: a cell with a difference that is not one of them (text the Rust side changed, a missing paragraph kind, a different cell count) stays
a difference and fails the run. Nothing but the text of a cell is replaced (its paragraphs, by Python's), and only in a cell with an explanation; the table, the rows, the
cells' properties and every other cell are compared as before. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import copy
import difflib
import json
import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from passages_docx_compare import El


@dataclass(frozen=True)
class TextAllowance:
    name: str
    reason: str


WHITE_SPACE = TextAllowance(
    "text-white-space",
    "a cell with Python's text but for white space inside it: the words of `\\w` markup and the notes are taken as written (`nôtre:` for `nôtre :`, `Pai.` for `Pai .`), and STET's paragraphs "
    "are separated by a space instead of run together (flags tight_word_markup, tight_notes, spaced_flat_text)",
)
HEADINGS = TextAllowance(
    "text-headings-apart",
    "Python's cell has text the Rust cell does not: the section headings that follow a verse stay out of the verse (flag headings_apart; Python's sidecar nests them in it). The Rust cell "
    "may only have less text than Python's, never text Python's lacks",
)
MIDDLE = TextAllowance(
    "text-middle-chapters",
    "the Rust cell of a reference that crosses chapters has text Python's lacks: the chapters between the two ends (flag middle_chapters; Python takes the tail of the first and the head of the last and skips the rest)",
)
BRIDGE = TextAllowance(
    "text-bridge-under-member",
    "the Rust cell has text Python's lacks and it names a bridge (`19-20`): a verse written inside a bridge shows the bridge's text with a note (flags bridge_text_under_each_member, bridge_aware_lookup; Python's cell is empty)",
)
MORE_VERSES = TextAllowance(
    "text-more-verses",
    "the Rust cell has text Python's lacks: every verse of a STET range or list is printed (flag accumulate_verses; Python prints only the last) and a verse written ` 5` or `05` is found "
    "(flag lenient_verse_grammar; Python leaves the cell empty)",
)
BOOK_NAME = TextAllowance(
    "text-book-name-as-written",
    "a cell whose text is Python's once letter case and white space are set aside: a book name is shown exactly as the source writes it (captain, 2026-12-08, K5), where Python's normalisation "
    "writes the first letter upper case and the rest lower case (`Youê` against `youê`, `1Peter` against `1 Peter`, a roman numeral `I Juan` against Python's `1 Juan`). Only the letters' case, the white space or that numeral differ; a changed letter is never explained",
)
VERSE_NUMBER = TextAllowance(
    "verse-number-shown",
    "the Rust cell has a verse number Python's lacks (flags verse_numbers_shown of STET and cross_chapter_number of Passages, captain 2026-12-12: a STET cell shows the number of each verse, with the "
    "source's own letters, `4a`, `5-6`; the first verse of a new chapter in a Passages cell shows `4:1`), or both segments of a verse (flag segments_together: `4a` and `4b`; Python prints one). "
    "The text inserted is a label (digits with letters, a dash, a comma or a colon) or, in a cell with both segments of a verse (`4a` and `4b`), the segment's text, never other text",
)
MISSING_NOTE = TextAllowance(
    "verse-missing-note",
    "the Rust cell has the quiet note of the reader's language where a verse is not in this Bible (flag missing_verse_note, captain 2026-12-12, D4: the number of the verse and `not in this Bible`; "
    "the words are the catalog's `common_verse_missing_note`, in English and in each drafted language). Python's cell has nothing there",
)
BRIDGE_ONCE = TextAllowance(
    "verse-bridge-printed-once",
    "Python's cell has a bridge's text more than once, under each member verse asked, and the Rust cell has it once under the bridge's own label (flag bridge_printed_once, captain 2026-12-12, D2): "
    "the text Python has and the Rust cell lacks is a copy of text the Rust cell has",
)
NOTE_LANGUAGE = TextAllowance(
    "note-language-in-context",
    "the Rust cell has the note of a bridge in the words of the language of its column (flag note_language_in_context, captain 2026-12-12) where Python writes the source language's words in both "
    "columns: the sentence is a known wording of the catalog's `common_bridge_note` on both sides and its label is the same, everything else in the cell is Python's",
)
VERSE_NUMBERS: tuple[TextAllowance, ...] = (VERSE_NUMBER, MISSING_NOTE, BRIDGE_ONCE)
ROW_PLANNING = TextAllowance(
    "text-row-planning",
    "a row that has a cell differing by one of the allowances above is kept together or broken before a page on its own text: its `cantSplit` and `pageBreakBefore` are Python's",
)
BADGE = TextAllowance(
    "stet-badge-counts-references",
    "a reference cell whose text is Python's but for the occurrence badge `(i/n)` (flag badge_counts_references, S2, captain 2026-12-10): the total counts references like the running index "
    "(Python adds a range's verses, so `John 3:16-17` once is `(1/2)`), and the note marker `(*)`, `(**)`, `(***)` is not part of a reference's identity (Python counts `X` and `X (*)` apart). "
    "The name and the passage in the cell are Python's",
)
NOTE_MARKER = TextAllowance(
    "stet-note-marker-book-name",
    "a reference cell with Python's passage and badge whose book name differs, in a row whose reference has a note marker of one to three asterisks or a range or a list (flag localize_any_tail, S5, "
    "captain 2026-12-10): the book name is the language's, where Python keeps the source file's name for every tail but one verse with `(*)` or `(**)`",
)
HEADING_WORDS = TextAllowance(
    "stet-heading-words",
    "a word's heading that is Python's once commas and white space are set aside (flag heading_separator, S21, captain 2026-12-10): the words of an entry are joined with a comma and a space, "
    "`love, loved`, where Python writes `loveloved` or `love,loved (G25)`. Only the separators differ",
)
EMPTY_ROW = TextAllowance(
    "stet-empty-row-skipped",
    "the empty heading and the table with only its header row that Python makes of a completely empty row of the source table are not in the Rust document (flag skip_suspect_rows, S7, captain "
    "2026-12-10: the row is skipped and the findings file says so with `source_row_empty`); counted in entries. A Rust document with such a heading of its own explains nothing",
)
STET_READING: tuple[TextAllowance, ...] = (BADGE, NOTE_MARKER, HEADING_WORDS, EMPTY_ROW)
STET_READING_NAMES = frozenset(a.name for a in STET_READING)
TEXT_ALLOWANCES: tuple[TextAllowance, ...] = (WHITE_SPACE, HEADINGS, MIDDLE, BRIDGE, MORE_VERSES, BOOK_NAME, *STET_READING, *VERSE_NUMBERS, NOTE_LANGUAGE, ROW_PLANNING)
TEXT_ALLOWANCE_NAMES = frozenset(a.name for a in TEXT_ALLOWANCES)

# a verse label as it is printed: digits, with a letter, a dash, a comma or a colon in it (`16`, `4a`, `5-6`, `8,9`, `4:1`, the `4:` of a new chapter); a glued word (`7The`) moves text and is
# the white space allowance's, not this one's
LABEL = re.compile(r"(?:\d+:)?\d+[a-z]?(?:[-–,]\d+[a-z]?)*|\d+:|[-–,]\d*[a-z]?")
CATALOG = Path(__file__).resolve().parents[1] / "crates" / "doc-l10n" / "catalog"


# both segments of a verse in one cell (`4a` ... `4b`): `segments_together` prints each with its label, where Python prints one of them
SEGMENTS = re.compile(r"\d+a.*\d+b")


def missing_notes() -> frozenset[str]:
    """The quiet note of a verse that is not in a Bible, in English and in every drafted language (white space removed), read from the catalog."""
    found: set[str] = set()
    for path in [CATALOG / "en.json", *sorted((CATALOG / "draft").glob("*.json"))]:
        if path.name.endswith(".states.json"):
            continue
        value = json.loads(path.read_text(encoding="utf-8")).get("common_verse_missing_note")
        if isinstance(value, str) and value.strip():
            found.add(WHITE.sub("", value))
    return frozenset(found)


# a bridge's label as the note prints it: `5-6`, `19-20`, `8,9`, with a letter after a number (`4a-5`)
BRIDGE_NOTE_LABEL = r"\d+[a-z]?(?:[-–,]\d+[a-z]?)*"
BRIDGE_TOKEN = "\x00bridge\x00"


def bridge_note_patterns() -> tuple[re.Pattern[str], ...]:
    """The wording of the note of a bridge in English and in every drafted language, as patterns over text with its white space removed, the label a group: read from the catalog."""
    found: list[re.Pattern[str]] = []
    for path in [CATALOG / "en.json", *sorted((CATALOG / "draft").glob("*.json"))]:
        if path.name.endswith(".states.json"):
            continue
        value = json.loads(path.read_text(encoding="utf-8")).get("common_bridge_note")
        if not isinstance(value, str) or "{label}" not in value:
            continue
        before, _, after = value.partition("{label}")
        found.append(re.compile(re.escape(WHITE.sub("", before)) + f"({BRIDGE_NOTE_LABEL})" + re.escape(WHITE.sub("", after))))
    return tuple(found)


def bridge_notes(text: str) -> list[str]:
    """The notes of a bridge in `text` (white space removed), each as its wording with the label in it, in the order they stand."""
    hits: list[tuple[int, str]] = []
    for pattern in bridge_note_patterns():
        hits += [(m.start(), m.group(0)) for m in pattern.finditer(text)]
    return [note for _, note in sorted(hits)]


def without_bridge_wording(text: str) -> str:
    """`text` (white space removed) with each note of a bridge reduced to its label, so the same note in two languages reads the same."""
    for pattern in sorted(bridge_note_patterns(), key=lambda q: -len(q.pattern)):
        text = pattern.sub(lambda m: BRIDGE_TOKEN + m.group(1) + BRIDGE_TOKEN, text)
    return text


def is_copy(chunk: str, other: str) -> bool:
    """Whether `chunk` (white space removed), set aside its verse numbers at the edges, is a copy of text in `other`: a bridge's text printed once instead of under each member."""
    core = chunk.strip("0123456789,-–:")
    return len(core) >= 8 and core in other


def without_notes(chunk: str) -> str:
    """`chunk` (white space removed) with every note of a missing verse taken out."""
    for note in sorted(missing_notes(), key=len, reverse=True):
        chunk = chunk.replace(note, "")
    return chunk


def is_label_or_note(chunk: str) -> bool:
    """Whether `chunk` (white space removed) is made only of verse labels, with nothing but notes of a missing verse between them."""
    return re.fullmatch(f"(?:{LABEL.pattern})*", without_notes(chunk)) is not None


CROSS_CHAPTER = re.compile(r"\d+\s*:\s*\d+\s*[-–—]\s*\d+\s*:\s*\d+")
BRIDGE_LABEL = re.compile(r"\d+\s*[-–]\s*\d+")
WHITE = re.compile(r"\s+")


@dataclass
class TextCounts:
    """What the allowances explained in one pair of documents: cells per allowance name, and the cells that differ in all."""

    cells: dict[str, int] = field(default_factory=dict)
    differing: int = 0
    problems: list[str] = field(default_factory=list)

    def add(self, names: list[str]) -> None:
        self.differing += 1
        for n in names:
            self.cells[n] = self.cells.get(n, 0) + 1

    def add_other(self, name: str) -> None:
        """A difference that is not a cell (a heading, an entry): counted under its name, not in `differing`."""
        self.cells[name] = self.cells.get(name, 0) + 1


def paragraphs(tc: El) -> list[El]:
    return [k for k in tc.kids if k.tag == "p"]


def paragraph_text(p: El) -> str:
    return "".join(k.text for k in p.kids if k.tag == "atom")


def cell_text(tc: El) -> str:
    return "\n".join(paragraph_text(p) for p in paragraphs(tc))


def squash(text: str) -> str:
    return WHITE.sub("", text)


# A reference cell of the table: one paragraph `<book name> <chapter>:<verses>[ (<stars>)][ (<i>/<n>)]`. The text of the paragraph's runs is joined with the white space at the edge of
# each run removed, so the badge may follow the passage without a space.
REFERENCE_CELL = re.compile(r"^(?P<name>\S.*?)\s+(?P<tail>\d+:\d[0-9,\-\s]*?(?:\s*\(\*{1,3}\))?)\s*(?:\((?P<index>\d+)/(?P<total>\d+)\))?$")
# the tail DOC's Python localises (`extract_chapter_and_beyond`): one verse, with `(*)` or `(**)`
AS_BUILT_TAIL = re.compile(r"^\d+:\d+(\s*\(\*\*?\))?$")
NOTE_MARKER_TAIL = re.compile(r"\(\*{1,3}\)")
LEADING_NUMERAL = re.compile(r"^\s*(III|II|I)(?=[\s\u2060A-Z])", re.MULTILINE)


def numerals_as_digits(text: str) -> str:
    """A roman numeral that starts a line (`I Juan`) as the digit Python's normaliser writes (`1 Juan`); applied to both sides, so only a name that is the same either way matches."""
    return LEADING_NUMERAL.sub(lambda m: str(len(m.group(1))), text)


@dataclass(frozen=True)
class ReferenceCell:
    """A reference cell's text split into the book name, the tail (the passage with its note marker) and the occurrence badge."""

    name: str
    tail: str
    badge: str


def reference_cell(text: str) -> ReferenceCell | None:
    m = REFERENCE_CELL.match(text.strip())
    if m is None:
        return None
    badge = f"{m['index']}/{m['total']}" if m["index"] else ""
    return ReferenceCell(" ".join(m["name"].split()), squash(m["tail"]), badge)


def has_new_tail(tail: str) -> bool:
    """Whether a passage is one Python's `extract_chapter_and_beyond` does not localise: a note marker of one to three stars, a range or a list (one verse with `(*)` or `(**)` it does)."""
    return AS_BUILT_TAIL.fullmatch(tail) is None


def explain_reference(rust_text: str, python_text: str, allow: frozenset[str], row_tail: str | None, first_cell: bool) -> tuple[bool, list[str] | None]:
    """`(True, names)` for a reference cell on both sides: the allowances that explain it (`None`: it differs by something else, and `explain` goes on with the others, so these rules only add);
    `(False, None)` when the cells are not both reference cells. The book
    name differs only in a row whose reference (the source cell's tail in Python's document, `row_tail`) has a note marker, a range or a list; in the source cell itself only when
    its tail is one Python does not localise, in the target cell (which has no marker of its own: Python's tail there is a bare passage with a trailing space) when the row's is."""
    r, p = reference_cell(rust_text), reference_cell(python_text)
    if r is None or p is None:
        return False, None
    if r.tail != p.tail:
        return True, None
    names: list[str] = []
    if r.badge != p.badge:
        if BADGE.name not in allow:
            return True, None
        names.append(BADGE.name)
    if r.name != p.name:
        tail = row_tail if row_tail is not None else p.tail
        carries = has_new_tail(p.tail) if first_cell else (has_new_tail(tail) or NOTE_MARKER_TAIL.search(tail) is not None)
        if BOOK_NAME.name in allow and squash(numerals_as_digits(r.name)).casefold() == squash(numerals_as_digits(p.name)).casefold():
            names.append(BOOK_NAME.name)  # the letters' case of a name as the source writes it, with a badge that differs too
        elif NOTE_MARKER.name in allow and carries:
            names.append(NOTE_MARKER.name)
        else:
            return True, None
    return True, names or None


def explain(rust_text: str, python_text: str, reference_line: str, allow: frozenset[str], row_tail: str | None = None, first_cell: bool = False) -> list[str] | None:
    """The allowances that explain how the Rust cell's text differs from Python's, or `None` when something else does. Compared with all white space removed (the white-space
    allowance), the text of each side as one string: Python's characters the Rust side lacks are `delete`s, the Rust side's extra characters `insert`s; a `replace` (text the
    Rust side changed) is never explained."""
    r, p = squash(rust_text), squash(python_text)
    if r == p:
        return [WHITE_SPACE.name] if WHITE_SPACE.name in allow else None
    note_language = False
    if NOTE_LANGUAGE.name in allow and bridge_notes(r) != bridge_notes(p):
        # the note of a bridge in another language's words: with the wording taken out on both sides (the label stays), the cell is compared as before
        r, p = without_bridge_wording(r), without_bridge_wording(p)
        note_language = True
        if r == p:
            return [NOTE_LANGUAGE.name]
    if BOOK_NAME.name in allow and (r.casefold() == p.casefold() or squash(numerals_as_digits(rust_text)).casefold() == squash(numerals_as_digits(python_text)).casefold()):
        return [BOOK_NAME.name]
    if allow & STET_READING_NAMES:
        # purely additive: a reference cell these rules do not explain is looked at by the allowances below, as before
        _, ref = explain_reference(rust_text, python_text, allow, row_tail, first_cell)
        if ref is not None:
            return ref
    names: set[str] = set()
    for tag, i1, i2, j1, j2 in difflib.SequenceMatcher(None, p, r, autojunk=False).get_opcodes():
        if tag == "equal":
            continue
        if tag in ("delete", "replace") and BRIDGE_ONCE.name in allow and is_copy(p[i1:i2], r) and (tag == "delete" or is_label_or_note(r[j1:j2])):
            names.add(BRIDGE_ONCE.name)
        elif tag == "delete" and HEADINGS.name in allow:
            names.add(HEADINGS.name)
        elif tag == "insert" and MISSING_NOTE.name in allow and without_notes(r[j1:j2]) != r[j1:j2] and is_label_or_note(r[j1:j2]):
            names.add(MISSING_NOTE.name)
        elif tag == "insert" and VERSE_NUMBER.name in allow and (is_label_or_note(r[j1:j2]) or SEGMENTS.search(r) is not None):
            names.add(VERSE_NUMBER.name)
        elif tag == "insert" and CROSS_CHAPTER.search(reference_line) and MIDDLE.name in allow:
            names.add(MIDDLE.name)
        elif tag == "insert" and BRIDGE_LABEL.search(r[j1:j2]) and BRIDGE.name in allow:
            names.add(BRIDGE.name)
        elif tag == "insert" and MORE_VERSES.name in allow:
            names.add(MORE_VERSES.name)
        else:
            return None
    if note_language:
        names.add(NOTE_LANGUAGE.name)
    return sorted(names)


def apply(rust_body: El, python_body: El, allow: frozenset[str]) -> TextCounts:
    """Replace, in `rust_body` (already normalised, on a copy), the paragraphs of each cell whose difference from Python's cell is explained by `allow`, and the row properties
    of its row, with Python's; count what was explained. Tables of different shapes are left alone (the comparison reports them)."""
    counts = TextCounts()
    if not (allow & TEXT_ALLOWANCE_NAMES):
        return counts
    if EMPTY_ROW.name in allow:
        drop_empty_row_entries(rust_body, python_body, counts)
    if HEADING_WORDS.name in allow:
        explain_headings(rust_body, python_body, counts)
    rust_rows = [e for e in _walk(rust_body) if e.tag == "tr"]
    python_rows = [e for e in _walk(python_body) if e.tag == "tr"]
    if len(rust_rows) != len(python_rows):
        return counts
    for rr, pr in zip(rust_rows, python_rows):
        rust_cells = [k for k in rr.kids if k.tag == "tc"]
        python_cells = [k for k in pr.kids if k.tag == "tc"]
        if len(rust_cells) != len(python_cells):
            continue
        row_changed = False
        row_reference = reference_cell(cell_text(python_cells[0])) if python_cells else None
        row_tail = row_reference.tail if row_reference is not None else None
        for index, (rc, pc) in enumerate(zip(rust_cells, python_cells)):
            if rc.render() == pc.render():
                continue
            rp = paragraphs(rc)
            line = paragraph_text(rp[0]) if rp else ""
            names = explain(cell_text(rc), cell_text(pc), line, allow, row_tail, index == 0)
            if names is None:
                continue
            counts.add(names)
            rc.kids = [k for k in rc.kids if k.tag != "p"] + [copy.deepcopy(k) for k in pc.kids if k.tag == "p"]
            row_changed = True
        if row_changed and ROW_PLANNING.name in allow:
            rr.kids = [k for k in rr.kids if k.tag != "trPr"]
            pr_props = [copy.deepcopy(k) for k in pr.kids if k.tag == "trPr"]
            rr.kids = pr_props + rr.kids
            counts.cells[ROW_PLANNING.name] = counts.cells.get(ROW_PLANNING.name, 0) + 1
    return counts


HEADING_STYLES = frozenset({"Heading", "Heading1", "Heading2"})
SEPARATORS = re.compile(r"[\s,]+")


def is_heading(p: El) -> bool:
    ppr = p.find("pPr")
    style = ppr.find("pStyle") if ppr is not None else None
    return p.tag == "p" and style is not None and style.attrs.get("val", "") in HEADING_STYLES


def body_element(root: El) -> El:
    """The `w:body` of a document root (the roots here are `w:document`); a root that is the body itself, as is."""
    return root if root.tag == "body" else (root.find("body") or root)


def drop_empty_row_entries(rust_root: El, python_root: El, counts: TextCounts) -> None:
    """S7: remove from Python's body each empty heading directly followed by a table with its header row only (what a completely empty row of the source table makes), when the
    Rust body has no empty heading at all (it skipped the row). Counted per entry."""
    rust_body, python_body = body_element(rust_root), body_element(python_root)
    if any(is_heading(k) and not paragraph_text(k).strip() for k in rust_body.kids):
        return
    kept: list[El] = []
    i = 0
    kids = python_body.kids
    while i < len(kids):
        k = kids[i]
        nxt = kids[i + 1] if i + 1 < len(kids) else None
        if is_heading(k) and not paragraph_text(k).strip() and nxt is not None and nxt.tag == "tbl" and sum(1 for r in nxt.kids if r.tag == "tr") == 1:
            counts.add_other(EMPTY_ROW.name)
            i += 2
            continue
        kept.append(k)
        i += 1
    python_body.kids = kept


def explain_headings(rust_root: El, python_root: El, counts: TextCounts) -> None:
    """S21: a word's heading that is Python's once commas and white space are set aside takes Python's text (the paragraph properties stay the Rust side's); counted per heading.
    Only when both documents have the same number of headings (the tables are compared as before)."""
    rust_headings = [k for k in body_element(rust_root).kids if is_heading(k)]
    python_headings = [k for k in body_element(python_root).kids if is_heading(k)]
    if len(rust_headings) != len(python_headings):
        return
    for rp, pp in zip(rust_headings, python_headings):
        rt, pt = paragraph_text(rp), paragraph_text(pp)
        if rt == pt or SEPARATORS.sub("", rt) != SEPARATORS.sub("", pt):
            continue
        rp.kids = [k for k in rp.kids if k.tag == "pPr"] + [copy.deepcopy(k) for k in pp.kids if k.tag != "pPr"]
        counts.add_other(HEADING_WORDS.name)


def _walk(el: El) -> list[El]:
    out = [el]
    for k in el.kids:
        out += _walk(k)
    return out


def report(total_cells: int, counts: TextCounts) -> list[str]:
    """The lines a run prints for the allowances: each name with the cells it explained, then its reason."""
    lines = [f"text allowances (the product default against Python's text; {counts.differing} of {total_cells} cells differ, every one explained below):"]
    units = {ROW_PLANNING.name: "rows", HEADING_WORDS.name: "headings", EMPTY_ROW.name: "entries"}
    for a in TEXT_ALLOWANCES:
        lines.append(f"  - {a.name} ({counts.cells.get(a.name, 0)} {units.get(a.name, 'cells')}): {a.reason}")
    return lines
