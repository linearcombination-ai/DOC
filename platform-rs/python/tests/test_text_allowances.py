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
PASSAGES = ta.TEXT_ALLOWANCE_NAMES - {ta.MORE_VERSES.name}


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
