"""Tests of `ci/text_allowances.py`: the named text allowances of the comparison of the product default with Python's text. Each allowance explains one kind of difference,
counts the cells, and nothing else is hidden. mypy --strict clean, no typing.Any."""

from __future__ import annotations

import sys
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "ci"))
import passages_docx_compare as pdc  # noqa: E402
import text_allowances as ta  # noqa: E402

NS = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
STYLES = f'<w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>'
PASSAGES = ta.TEXT_ALLOWANCE_NAMES - {ta.MORE_VERSES.name} - ta.STET_READING_NAMES


def para(text: str) -> str:
    return f'<w:p><w:pPr><w:keepNext/></w:pPr><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>'


def row(*paragraphs: str, props: str = "") -> str:
    pr = f"<w:trPr>{props}</w:trPr>" if props else ""
    return f"<w:tr>{pr}<w:tc><w:tcPr><w:tcW w:w=\"4873\" w:type=\"dxa\"/></w:tcPr>{''.join(paragraphs)}</w:tc></w:tr>"


def doc(path: Path, *rows: str) -> pdc.Doc:
    body = f'<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="4873"/></w:tblGrid>{"".join(rows)}</w:tbl>'
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("word/document.xml", f'<w:document {NS}><w:body>{body}<w:sectPr/></w:body></w:document>')
        z.writestr("word/header1.xml", f"<w:hdr {NS}><w:p/></w:hdr>")
        z.writestr("word/footer1.xml", f"<w:ftr {NS}><w:p/></w:ftr>")
        z.writestr("word/styles.xml", STYLES)
    return pdc.load_docx(path)


def check(tmp: Path, rust_rows: list[str], python_rows: list[str], allow: frozenset[str]) -> tuple[list[str], ta.TextCounts]:
    rust, python = doc(tmp / "r.docx", *rust_rows), doc(tmp / "p.docx", *python_rows)
    return pdc.compare(rust, python, allow), pdc.text_counts(rust, python, allow)


def test_without_the_allowances_every_text_difference_is_a_difference(tmp_path: Path) -> None:
    diffs, counts = check(tmp_path, [row(para("John 3:35"), para("nôtre:"))], [row(para("John 3:35"), para("nôtre :"))], frozenset())
    assert diffs and counts.differing == 0


def test_white_space_inside_a_cell_is_the_white_space_allowance(tmp_path: Path) -> None:
    diffs, counts = check(tmp_path, [row(para("John 3:35"), para("nôtre: Dieu. Pai."))], [row(para("John 3:35"), para("nôtre : Dieu. Pai ."))], PASSAGES)
    assert diffs == [] and counts.cells == {ta.WHITE_SPACE.name: 1} | {ta.ROW_PLANNING.name: 1}


def test_a_heading_python_printed_in_the_verse_is_allowed_only_as_less_text_on_the_rust_side(tmp_path: Path) -> None:
    py = [row(para("Jude 1:1"), para("First verse."), para("A section heading"))]
    diffs, counts = check(tmp_path, [row(para("Jude 1:1"), para("First verse."))], py, PASSAGES)
    assert diffs == [] and counts.cells[ta.HEADINGS.name] == 1
    # the Rust cell having text Python's lacks is not this allowance
    diffs, _ = check(tmp_path, [row(para("Jude 1:1"), para("First verse."), para("Invented text"))], [row(para("Jude 1:1"), para("First verse."))], PASSAGES)
    assert diffs


def test_the_chapters_between_are_allowed_only_in_a_cell_whose_reference_crosses_chapters(tmp_path: Path) -> None:
    rust = [row(para("John 3:35-5:2"), para("35 Father. 36 Believes."), para("1 Chapter four. 2 More."), para("1 Five. 2 End."))]
    python = [row(para("John 3:35-5:2"), para("35 Father. 36 Believes."), para("1 Five. 2 End."))]
    diffs, counts = check(tmp_path, rust, python, PASSAGES)
    assert diffs == [] and counts.cells[ta.MIDDLE.name] == 1
    diffs, _ = check(tmp_path, [row(para("John 3:35"), para("35 Father."), para("Extra chapter text"))], [row(para("John 3:35"), para("35 Father."))], PASSAGES)
    assert diffs, "extra text in a single-chapter cell is not explained"


def test_a_bridge_under_a_member_verse_is_allowed_when_the_extra_text_names_the_bridge(tmp_path: Path) -> None:
    python = [row(para("Jude 1:3"))]
    diffs, counts = check(tmp_path, [row(para("Jude 1:3"), para("2 Text of the bridge 2-3. The bridge's words."))], python, PASSAGES)
    assert diffs == [] and counts.cells[ta.BRIDGE.name] == 1


def test_more_verses_is_a_stet_allowance_only(tmp_path: Path) -> None:
    rust = [row(para("Jude 1:5-7"), para("alpha six seven"))]
    python = [row(para("Jude 1:5-7"), para("seven"))]
    diffs, _ = check(tmp_path, rust, python, PASSAGES)
    assert diffs, "Passages never explains extra verses this way"
    diffs, counts = check(tmp_path, rust, python, ta.TEXT_ALLOWANCE_NAMES)
    assert diffs == [] and counts.cells[ta.MORE_VERSES.name] == 1


def test_a_book_name_that_differs_only_in_letter_case_is_the_book_name_allowance(tmp_path: Path) -> None:
    diffs, counts = check(tmp_path, [row(para("Ephésiens Youê 2:8"), para("Texte."))], [row(para("Ephésiens youê 2:8"), para("Texte."))], ta.TEXT_ALLOWANCE_NAMES)
    assert diffs == [] and counts.cells[ta.BOOK_NAME.name] == 1
    diffs, counts = check(tmp_path, [row(para("I Juan 2:28"), para("Texte."))], [row(para("1 Juan 2:28"), para("Texte."))], ta.TEXT_ALLOWANCE_NAMES)
    assert diffs == [] and counts.cells[ta.BOOK_NAME.name] == 1
    # a changed letter is not the case of a letter
    diffs, counts = check(tmp_path, [row(para("Ephésiens Youa 2:8"), para("Texte."))], [row(para("Ephésiens youê 2:8"), para("Texte."))], ta.TEXT_ALLOWANCE_NAMES)
    assert diffs and counts.differing == 0
    # and not without the allowance
    diffs, counts = check(tmp_path, [row(para("Ephésiens Youê 2:8"), para("Texte."))], [row(para("Ephésiens youê 2:8"), para("Texte."))], frozenset())
    assert diffs and counts.differing == 0


def test_changed_text_is_never_explained(tmp_path: Path) -> None:
    diffs, counts = check(tmp_path, [row(para("Jude 1:1"), para("The Rust words"))], [row(para("Jude 1:1"), para("Python's words"))], ta.TEXT_ALLOWANCE_NAMES)
    assert diffs and counts.differing == 0


def test_only_the_explained_rows_take_pythons_planning_properties(tmp_path: Path) -> None:
    py_explained = row(para("Jude 1:1"), para("Text."), para("Heading"), props="<w:cantSplit/>")
    rust_explained = row(para("Jude 1:1"), para("Text."), props="")
    same_py, same_rust = row(para("Jude 1:2"), para("Two."), props="<w:cantSplit/>"), row(para("Jude 1:2"), para("Two."), props="")
    diffs, counts = check(tmp_path, [rust_explained, same_rust], [py_explained, same_py], PASSAGES)
    assert diffs, "the second row differs only in its row property and it is not explained: it stays a difference"
    assert counts.cells[ta.ROW_PLANNING.name] == 1
    assert all("tbl[3]" in d for d in diffs), diffs  # the path says: child 3 of the table, its second row


def test_the_report_names_every_allowance_with_its_count(tmp_path: Path) -> None:
    _, counts = check(tmp_path, [row(para("Jude 1:1"), para("a b"))], [row(para("Jude 1:1"), para("a  b "))], PASSAGES)
    text = "\n".join(ta.report(1, counts))
    for a in ta.TEXT_ALLOWANCES:
        assert a.name in text


# --- the four reading flags of STET (S2, S5, S7, S21): one named allowance each, narrow, STET only ----------------------------------------------------------------


def row2(*cells: str) -> str:
    """A row of several cells, each one paragraph."""
    return "<w:tr>" + "".join(f'<w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr>{para(c)}</w:tc>' for c in cells) + "</w:tr>"


def heading(text: str, style: str = "Heading2") -> str:
    return f'<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr>' + (f'<w:r><w:t xml:space="preserve">{text}</w:t></w:r>' if text else "") + "</w:p>"


def table(*rows: str) -> str:
    return f'<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid>{"".join(rows)}</w:tbl>'


def doc_body(path: Path, body: str) -> pdc.Doc:
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("word/document.xml", f"<w:document {NS}><w:body>{body}<w:sectPr/></w:body></w:document>")
        z.writestr("word/header1.xml", f"<w:hdr {NS}><w:p/></w:hdr>")
        z.writestr("word/footer1.xml", f"<w:ftr {NS}><w:p/></w:ftr>")
        z.writestr("word/styles.xml", STYLES)
    return pdc.load_docx(path)


def check_body(tmp: Path, rust: str, python: str, allow: frozenset[str] = ta.TEXT_ALLOWANCE_NAMES) -> tuple[list[str], ta.TextCounts]:
    r, p = doc_body(tmp / "r.docx", rust), doc_body(tmp / "p.docx", python)
    return pdc.compare(r, p, allow), pdc.text_counts(r, p, allow)


def test_s2_the_badge_of_a_range_that_occurs_once_and_the_marker_apart_are_the_badge_allowance(tmp_path: Path) -> None:
    # Python counted the range's two verses: `(1/2)`; the product counts references: no badge
    diffs, counts = check(tmp_path, [row2("John 3:16-17", "Juan 3:16-17")], [row2("John 3:16-17(1/2)", "Juan 3:16-17(1/2)")], ta.TEXT_ALLOWANCE_NAMES)
    assert diffs == [] and counts.cells[ta.BADGE.name] == 2
    # X and X (*) count together: Python had no badge on either, the product (1/2) and (2/2)
    diffs, counts = check(tmp_path, [row2("John 3:16(1/2)"), row2("John 3:16 (*)(2/2)")], [row2("John 3:16"), row2("John 3:16 (*)")], ta.TEXT_ALLOWANCE_NAMES)
    assert diffs == [] and counts.cells[ta.BADGE.name] == 2
    # a different total (it is the badge: both sides have one)
    diffs, counts = check(tmp_path, [row2("John 3:16(1/2)")], [row2("John 3:16(1/3)")], ta.TEXT_ALLOWANCE_NAMES)
    assert diffs == [] and counts.cells[ta.BADGE.name] == 1


def test_s2_only_the_badge_may_differ_and_a_passage_book_or_letter_that_differs_is_not_explained(tmp_path: Path) -> None:
    # a passage or a name that differs is never credited to the badge allowance (the older, broader allowances may still explain an inserted or a missing letter, as before)
    for rust, python in [("John 3:17(1/2)", "John 3:16"), ("Jahn 3:16(1/2)", "John 3:16")]:
        _, counts = check(tmp_path, [row2(rust)], [row2(python)], ta.TEXT_ALLOWANCE_NAMES)
        assert ta.BADGE.name not in counts.cells and ta.NOTE_MARKER.name not in counts.cells, (rust, python)
    # the rules only add: text the older allowances explain (a name that is only longer or shorter) is not credited to the badge or the marker
    _, counts = check(tmp_path, [row2("Jon 3:16(1/2)")], [row2("John 3:16")], ta.TEXT_ALLOWANCE_NAMES)
    assert ta.BADGE.name not in counts.cells and ta.NOTE_MARKER.name not in counts.cells
    # without the allowance it is not credited to it (before this allowance the missing badge was explained as text Python has and the Rust cell lacks, `text-headings-apart`)
    _, counts = check(tmp_path, [row2("John 3:16-17")], [row2("John 3:16-17(1/2)")], ta.TEXT_ALLOWANCE_NAMES - {ta.BADGE.name})
    assert ta.BADGE.name not in counts.cells
    # a Passages run never allows it (the existing `text-headings-apart` allowance explains any text Python has and the Rust cell lacks, as before; the badge allowance is not used)
    _, counts = check(tmp_path, [row2("John 3:16-17")], [row2("John 3:16-17(1/2)")], PASSAGES)
    assert ta.BADGE.name not in counts.cells


def test_s5_the_language_book_name_of_a_reference_with_a_note_marker_a_range_or_a_list(tmp_path: Path) -> None:
    for rust, python in [("Johannes 3:16 (***)", "John 3:16 (***)"), ("Johannes 3:16-17", "John 3:16-17"), ("Johannes 3:16, 18-19 (**)", "John 3:16, 18-19 (**)"), ("Johannes 3:16(***)(2/2)", "John 3:16(***)")]:
        diffs, counts = check(tmp_path, [row2(rust)], [row2(python)], ta.TEXT_ALLOWANCE_NAMES)
        assert diffs == [] and counts.cells[ta.NOTE_MARKER.name] == 1, (rust, python, diffs)
    # a single verse, plain or with `(*)` or `(**)`, was localised by Python: a different name there is not this allowance
    for rust, python in [("Johannes 3:16", "John 3:16"), ("Johannes 3:16 (*)", "John 3:16 (*)"), ("Johannes 3:16 (**)", "John 3:16 (**)")]:
        _, counts = check(tmp_path, [row2(rust)], [row2(python)], ta.TEXT_ALLOWANCE_NAMES)
        assert ta.NOTE_MARKER.name not in counts.cells, (rust, python)
    # a name that is a different word, not an added one, is a difference
    diffs, counts = check(tmp_path, [row2("Jacques 3:16 (***)")], [row2("Juan 3:16 (***)")], ta.TEXT_ALLOWANCE_NAMES - {ta.NOTE_MARKER.name})
    assert diffs and counts.differing == 0


def test_s5_the_target_cell_of_a_marked_row_has_the_language_name_and_a_plain_row_does_not(tmp_path: Path) -> None:
    # the target reference has no marker of its own: it is in the row of a reference that has one
    diffs, counts = check(tmp_path, [row2("John 3:16 (*)", "Juan 3:16")], [row2("John 3:16 (*)", "Juana 3:16")], ta.TEXT_ALLOWANCE_NAMES)
    assert diffs == [] and counts.cells[ta.NOTE_MARKER.name] == 1
    diffs, counts = check(tmp_path, [row2("John 3:16-17", "Juan 3:16-17")], [row2("John 3:16-17", "Juana 3:16-17")], ta.TEXT_ALLOWANCE_NAMES)
    assert diffs == [] and counts.cells[ta.NOTE_MARKER.name] == 1
    _, counts = check(tmp_path, [row2("John 3:16", "Juan 3:16")], [row2("John 3:16", "Juana 3:16")], ta.TEXT_ALLOWANCE_NAMES)
    assert ta.NOTE_MARKER.name not in counts.cells, "a plain single verse in the row: a different name is not this allowance"
    # the passage must be the same
    diffs, counts = check(tmp_path, [row2("John 3:16 (***)", "Juan 3:17")], [row2("John 3:16 (***)", "Juana 3:16")], ta.TEXT_ALLOWANCE_NAMES)
    assert diffs and counts.differing == 0
    # not in a Passages run
    diffs, _ = check(tmp_path, [row2("Johannes 3:16 (***)")], [row2("John 3:16 (***)")], PASSAGES)
    assert diffs


def test_s21_the_heading_words_differ_in_separators_only(tmp_path: Path) -> None:
    for rust, python in [("love, loved", "loveloved"), ("love, loved (G25)", "love,loved (G25)"), ("a, b, c", "abc")]:
        diffs, counts = check_body(tmp_path, heading(rust) + table(row2("x")), heading(python) + table(row2("x")))
        assert diffs == [] and counts.cells[ta.HEADING_WORDS.name] == 1, (rust, python, diffs)
    # a letter, a word or an order that differs is not a separator
    for rust, python in [("love, loved", "lovely"), ("love, loved", "loved, love"), ("love", "love, loved")]:
        diffs, counts = check_body(tmp_path, heading(rust) + table(row2("x")), heading(python) + table(row2("x")))
        assert diffs and ta.HEADING_WORDS.name not in counts.cells, (rust, python)
    # only a heading: a definition paragraph that differs by a comma is not explained
    diffs, _ = check_body(tmp_path, heading("w") + para("one, two") + table(row2("x")), heading("w") + para("onetwo") + table(row2("x")))
    assert diffs
    diffs, _ = check_body(tmp_path, heading("love, loved") + table(row2("x")), heading("loveloved") + table(row2("x")), PASSAGES)
    assert diffs, "a Passages run never allows it"


def test_s7_the_empty_heading_and_header_only_table_python_made_of_an_empty_row_are_not_in_the_rust_document(tmp_path: Path) -> None:
    entry = heading("love") + table(row2("h"), row2("John 3:16"))
    empty = heading("") + table(row2("h"))
    py_entry = heading("love") + table(row2("h"), row2("John 3:16"))
    diffs, counts = check_body(tmp_path, entry + entry, py_entry + empty + py_entry)
    assert diffs == [] and counts.cells[ta.EMPTY_ROW.name] == 1
    diffs, counts = check_body(tmp_path, entry, empty + py_entry + empty)
    assert diffs == [] and counts.cells[ta.EMPTY_ROW.name] == 2
    # it is not an allowance when Rust has an empty heading itself (it did not skip), nor for an empty heading with a table of more rows or with a definition between, nor for a word
    diffs, _ = check_body(tmp_path, entry + heading("") + table(row2("h")), py_entry + empty + empty)
    assert diffs
    diffs, _ = check_body(tmp_path, entry, py_entry + heading("") + table(row2("h"), row2("John 3:17")))
    assert diffs
    diffs, _ = check_body(tmp_path, entry, py_entry + heading("") + para("a definition") + table(row2("h")))
    assert diffs
    diffs, _ = check_body(tmp_path, entry, py_entry + heading("hate") + table(row2("h")))
    assert diffs, "a missing entry that has a word is not an empty row"
    diffs, _ = check_body(tmp_path, entry + entry, py_entry + empty + py_entry, ta.TEXT_ALLOWANCE_NAMES - {ta.EMPTY_ROW.name})
    assert diffs
    diffs, _ = check_body(tmp_path, entry + entry, py_entry + empty + py_entry, PASSAGES)
    assert diffs, "a Passages run never allows it"


def test_an_unrelated_difference_still_fails_with_every_reading_allowance_on(tmp_path: Path) -> None:
    """The negative test: the four reading allowances explain their own differences and nothing else in the same documents."""
    rust = heading("love, loved") + table(row2("h"), row2("Johannes 3:16-17", "Juan 3:16-17"), row2("A verse text.", "Un texto."))
    python = heading("loveloved") + table(row2("h"), row2("John 3:16-17(1/2)", "Juana 3:16-17(1/2)"), row2("A verse text.", "Un texto."))
    diffs, counts = check_body(tmp_path, rust, python)
    assert diffs == [], diffs
    assert counts.cells[ta.HEADING_WORDS.name] == 1 and counts.cells[ta.BADGE.name] == 2 and counts.cells[ta.NOTE_MARKER.name] == 2
    # the same documents with one unrelated change in a verse cell: the difference is reported
    diffs, _ = check_body(tmp_path, rust.replace("A verse text.", "A changed text."), python)
    assert diffs and "tbl" in diffs[0]
    # ... and with one changed letter in the heading
    diffs, _ = check_body(tmp_path, rust.replace("love, loved", "love, lovex"), python)
    assert diffs
    # ... and with the passage changed in a reference cell
    diffs, _ = check_body(tmp_path, rust.replace("Johannes 3:16-17", "Johannes 3:16-18"), python)
    assert diffs


def test_a_name_in_another_letter_case_with_a_badge_that_differs_is_both_allowances(tmp_path: Path) -> None:
    """The abu document: `Pierre Youê agnou klô 1:6` where Python wrote `youê`, and the product now has a badge Python's has not (X and X (*) count together)."""
    diffs, counts = check(tmp_path, [row2("Pierre Youê agnou klô 1:6(1/2)")], [row2("Pierre youê agnou klô 1:6")], ta.TEXT_ALLOWANCE_NAMES)
    assert diffs == [] and counts.cells[ta.BOOK_NAME.name] == 1 and counts.cells[ta.BADGE.name] == 1
    diffs, _ = check(tmp_path, [row2("Pierre Youa agnou klô 1:6(1/2)")], [row2("Pierre youê agnou klô 1:6")], ta.TEXT_ALLOWANCE_NAMES)
    assert diffs, "a changed letter is not the case of a letter"


# --- the verse numbers (captain 2026-12-12): three named allowances, in a STET run and in a Passages run ---------------------------------------------------------------


def test_a_verse_number_the_rust_cell_shows_and_python_does_not_is_the_verse_number_allowance(tmp_path: Path) -> None:
    rust = [row(para("John 3:16-17"), para("16 For God so loved. 17 God did not send."))]
    python = [row(para("John 3:16-17"), para("For God so loved. God did not send."))]
    diffs, counts = check(tmp_path, rust, python, ta.TEXT_ALLOWANCE_NAMES)
    assert diffs == [] and counts.cells[ta.VERSE_NUMBER.name] == 1
    rust = [row(para("John 3:35-4:2"), para("36 Whoever believes."), para("4:1 Now Jesus learned. 2 It was not."))]
    python = [row(para("John 3:35-4:2"), para("36 Whoever believes."), para("1 Now Jesus learned. 2 It was not."))]
    diffs, counts = check(tmp_path, rust, python, PASSAGES)
    assert diffs == [] and counts.cells[ta.VERSE_NUMBER.name] == 1


def test_a_label_with_letters_a_list_or_a_glued_word_is_a_label_and_other_text_is_not(tmp_path: Path) -> None:
    for label in ("4a", "5-6", "8,9", "07", "4:1"):
        diffs, _ = check(tmp_path, [row(para("John 6:4"), para(f"{label} The text."))], [row(para("John 6:4"), para("The text."))], PASSAGES)
        assert diffs == [], label
    diffs, _ = check(tmp_path, [row(para("John 6:4"), para("Invented The text."))], [row(para("John 6:4"), para("The text."))], PASSAGES)
    assert diffs, "words are not a label"


def test_both_segments_of_a_verse_are_the_verse_number_allowance_in_a_passages_run_too(tmp_path: Path) -> None:
    rust = [row(para("John 6:4"), para("4a The first part. 4b The second part."))]
    python = [row(para("John 6:4"), para("The first part."))]
    diffs, counts = check(tmp_path, rust, python, PASSAGES)
    assert diffs == [] and counts.cells[ta.VERSE_NUMBER.name] == 1
    diffs, _ = check(tmp_path, [row(para("John 6:4"), para("The first part. The second part."))], python, PASSAGES)
    assert diffs, "a second part with no label of its own is not explained"


def test_the_note_of_a_verse_that_is_not_in_this_bible_is_the_missing_note_allowance(tmp_path: Path) -> None:
    rust = [row(para("Juan 9:2-4"), para("2 La palabra. 3 not in this Bible 4 La palabra cuatro."))]
    python = [row(para("Juan 9:2-4"), para("La palabra. La palabra cuatro."))]
    diffs, counts = check(tmp_path, rust, python, PASSAGES)
    assert diffs == [] and counts.cells[ta.MISSING_NOTE.name] == 1
    diffs, _ = check(tmp_path, [row(para("Juan 9:2-4"), para("2 La palabra. 3 nothing here 4 La palabra cuatro."))], python, PASSAGES)
    assert diffs, "a note that is not the catalog's is not explained"
    assert "notinthisBible" in ta.missing_notes() and len(ta.missing_notes()) > 30, "the English note and the drafted languages' are read from the catalog"


def test_a_bridge_printed_once_instead_of_under_each_member_is_the_bridge_once_allowance(tmp_path: Path) -> None:
    rust = [row(para("Juan 5:5-6"), para("5-6 Un hombre enfermo. Jesús lo vio."))]
    python = [row(para("Juan 5:5-6"), para("5 Un hombre enfermo. Jesús lo vio."), para("6 Un hombre enfermo. Jesús lo vio."))]
    diffs, counts = check(tmp_path, rust, python, PASSAGES)
    assert diffs == [] and counts.cells[ta.BRIDGE_ONCE.name] == 1
    # text the Python cell has and the Rust cell lacks, that is not a copy of text the Rust cell has, is not this allowance
    diffs, counts = check(tmp_path, rust, [row(para("Juan 5:5-6"), para("5 Un hombre enfermo. Jesús lo vio. Texto que falta."))], ta.TEXT_ALLOWANCE_NAMES - {ta.HEADINGS.name})
    assert diffs and ta.BRIDGE_ONCE.name not in counts.cells


def test_the_note_of_a_bridge_in_the_words_of_its_columns_language_is_the_note_language_allowance(tmp_path: Path) -> None:
    # a STET document of a Spanish source and an English target: Python writes the Spanish words in both columns, the Rust target column the English ones (`note_language_in_context`)
    rust = [row(para("John 5:5"), para("5-6 One man was ill."), para("Text of the bridge 5-6."))]
    python = [row(para("John 5:5"), para("5-6 One man was ill."), para("Texto de los versículos unidos 5-6."))]
    diffs, counts = check(tmp_path, rust, python, PASSAGES)
    assert diffs == [] and counts.cells[ta.NOTE_LANGUAGE.name] == 1
    # without the allowance the difference stays
    diffs, _ = check(tmp_path, rust, python, PASSAGES - {ta.NOTE_LANGUAGE.name})
    assert diffs
    # the label is Python's: another bridge is not the same note
    diffs, _ = check(tmp_path, [row(para("John 5:5"), para("5-6 One man was ill."), para("Text of the bridge 5-7."))], python, PASSAGES)
    assert diffs
    # words that are not a wording of the catalog are not explained
    diffs, _ = check(tmp_path, [row(para("John 5:5"), para("5-6 One man was ill."), para("A note of my own 5-6."))], python, PASSAGES)
    assert diffs
    # text that differs besides the wording is still a difference
    diffs, _ = check(tmp_path, [row(para("John 5:5"), para("5-6 Another man was ill."), para("Text of the bridge 5-6."))], python, PASSAGES)
    assert diffs
    names = {n for n in ta.bridge_notes("Textofthebridge5-6.Textodelosversículosunidos8,9.")}
    assert names == {"Textofthebridge5-6.", "Textodelosversículosunidos8,9."}, "English and the drafted languages' wordings are read from the catalog"
