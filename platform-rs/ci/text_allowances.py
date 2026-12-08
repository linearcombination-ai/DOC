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

A cell is explained by these or it is not: a cell with a difference that is not one of them (text the Rust side changed, a missing paragraph kind, a different cell count) stays
a difference and fails the run. Nothing but the text of a cell is replaced (its paragraphs, by Python's), and only in a cell with an explanation; the table, the rows, the
cells' properties and every other cell are compared as before. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import copy
import difflib
import re
from dataclasses import dataclass, field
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
ROW_PLANNING = TextAllowance(
    "text-row-planning",
    "a row that has a cell differing by one of the allowances above is kept together or broken before a page on its own text: its `cantSplit` and `pageBreakBefore` are Python's",
)
TEXT_ALLOWANCES: tuple[TextAllowance, ...] = (WHITE_SPACE, HEADINGS, MIDDLE, BRIDGE, MORE_VERSES, BOOK_NAME, ROW_PLANNING)
TEXT_ALLOWANCE_NAMES = frozenset(a.name for a in TEXT_ALLOWANCES)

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


def paragraphs(tc: El) -> list[El]:
    return [k for k in tc.kids if k.tag == "p"]


def paragraph_text(p: El) -> str:
    return "".join(k.text for k in p.kids if k.tag == "atom")


def cell_text(tc: El) -> str:
    return "\n".join(paragraph_text(p) for p in paragraphs(tc))


def squash(text: str) -> str:
    return WHITE.sub("", text)


LEADING_NUMERAL = re.compile(r"^\s*(III|II|I)(?=[\s\u2060A-Z])", re.MULTILINE)


def numerals_as_digits(text: str) -> str:
    """A roman numeral that starts a line (`I Juan`) as the digit Python's normaliser writes (`1 Juan`); applied to both sides, so only a name that is the same either way matches."""
    return LEADING_NUMERAL.sub(lambda m: str(len(m.group(1))), text)


def explain(rust_text: str, python_text: str, reference_line: str, allow: frozenset[str]) -> list[str] | None:
    """The allowances that explain how the Rust cell's text differs from Python's, or `None` when something else does. Compared with all white space removed (the white-space
    allowance), the text of each side as one string: Python's characters the Rust side lacks are `delete`s, the Rust side's extra characters `insert`s; a `replace` (text the
    Rust side changed) is never explained."""
    r, p = squash(rust_text), squash(python_text)
    if r == p:
        return [WHITE_SPACE.name] if WHITE_SPACE.name in allow else None
    if BOOK_NAME.name in allow and (r.casefold() == p.casefold() or squash(numerals_as_digits(rust_text)).casefold() == squash(numerals_as_digits(python_text)).casefold()):
        return [BOOK_NAME.name]
    names: set[str] = set()
    for tag, _i1, _i2, j1, j2 in difflib.SequenceMatcher(None, p, r, autojunk=False).get_opcodes():
        if tag == "equal":
            continue
        if tag == "delete" and HEADINGS.name in allow:
            names.add(HEADINGS.name)
        elif tag == "insert" and CROSS_CHAPTER.search(reference_line) and MIDDLE.name in allow:
            names.add(MIDDLE.name)
        elif tag == "insert" and BRIDGE_LABEL.search(r[j1:j2]) and BRIDGE.name in allow:
            names.add(BRIDGE.name)
        elif tag == "insert" and MORE_VERSES.name in allow:
            names.add(MORE_VERSES.name)
        else:
            return None
    return sorted(names)


def apply(rust_body: El, python_body: El, allow: frozenset[str]) -> TextCounts:
    """Replace, in `rust_body` (already normalised, on a copy), the paragraphs of each cell whose difference from Python's cell is explained by `allow`, and the row properties
    of its row, with Python's; count what was explained. Tables of different shapes are left alone (the comparison reports them)."""
    counts = TextCounts()
    if not (allow & TEXT_ALLOWANCE_NAMES):
        return counts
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
        for rc, pc in zip(rust_cells, python_cells):
            if rc.render() == pc.render():
                continue
            rp = paragraphs(rc)
            line = paragraph_text(rp[0]) if rp else ""
            names = explain(cell_text(rc), cell_text(pc), line, allow)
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


def _walk(el: El) -> list[El]:
    out = [el]
    for k in el.kids:
        out += _walk(k)
    return out


def report(total_cells: int, counts: TextCounts) -> list[str]:
    """The lines a run prints for the allowances: each name with the cells it explained, then its reason."""
    lines = [f"text allowances (the product default against Python's text; {counts.differing} of {total_cells} cells differ, every one explained below):"]
    for a in TEXT_ALLOWANCES:
        lines.append(f"  - {a.name} ({counts.cells.get(a.name, 0)} {'rows' if a is ROW_PLANNING else 'cells'}): {a.reason}")
    return lines
