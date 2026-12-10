"""`ci/pdf_parts_check.py`: the check of the look's HTML (the HTML the PDF is made from) for the bug that lost 625 of es-419's Translation Words entries in the Word file. It passes the look's
well-formed Translation Words HTML and fails on the exact old shape (`<h2 id="es-419-groan>Gemido</h2>`: an id cut at the space of `groan (3)`), on a list link to an id that is defined twice or
not at all or goes to another word, on an id with white space and on an entry of the web HTML the look lost. Run from platform-rs: `python -m pytest python/tests`. mypy --strict clean, no typing.Any."""

from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "ci"))
import docx_check  # noqa: E402
import pdf_parts_check  # noqa: E402

GOOD_PART_A = '<h2 id="xx-a">A</h2>\n'
GOOD_PART_B = "<p>b</p>\n"
HEAD = "<html><head><style>p > a { color: red } a[href=\"#x\"] { top: 0 }</style></head><body>\n"
LIST = '<p class="tw-list"><a href="#es-419-groan--3-">Gemido</a>, <a href="#es-419-name">Nombre</a>, <a href="#es-419-pagan--4-">Pagano</a></p>\n'
ENTRIES = (
    '<h2 id="es-419-groan--3-">Gemido</h2>\n<p>Gemir es ...</p>\n'
    '<h2 id="es-419-name">Nombre, nombres</h2>\n<p>Un nombre es ...</p>\n'
    '<h2 id="es-419-pagan--4-">Pagano</h2>\n<p>Un pagano es ...</p>\n'
    '<h2 id="es-419-time">Tiempo</h2>\n<p>El tiempo es ...</p>\n'
)
GOOD = HEAD + LIST + ENTRIES + "</body></html>\n"
# the web HTML (before the look): the same entries as `h3` with the file stem as it is (spaces), the words as the article says them
WEB = '<h3 id="es-419-groan (3)">Gemido</h3>\n<h3 id="es-419-name">Nombre, nombres</h3>\n<h3 id="es-419-pagan (4)">Pagano</h3>\n<h3 id="es-419-time">Tiempo</h3>\n'


def test_the_looks_well_formed_html_has_no_problem() -> None:
    assert pdf_parts_check.check(GOOD, WEB) == []
    assert pdf_parts_check.check(GOOD) == []


def test_the_old_bug_an_id_cut_at_the_space_fails_the_quote_check() -> None:
    # what look.rs wrote for `groan (3).md`: the value was cut at the space, the quote never closed (the real shape from the dumped parts)
    old = GOOD.replace('<h2 id="es-419-groan--3-">Gemido</h2>', '<h2 id="es-419-groan>Gemido</h2>')
    problems = pdf_parts_check.quotes_balanced(old)
    assert len(problems) == 1 and '<h2 id="es-419-groan>' in problems[0], problems
    assert pdf_parts_check.check(old, WEB), "the whole check fails on it"
    assert pdf_parts_check.quotes_balanced(GOOD) == []


def test_the_old_bug_also_fails_the_list_and_entry_checks() -> None:
    old = GOOD.replace('<h2 id="es-419-groan--3-">Gemido</h2>', '<h2 id="es-419-groan>Gemido</h2>')
    problems = pdf_parts_check.check(old, WEB)
    assert any(p.startswith("quotes:") for p in problems)
    assert any(p.startswith("list links:") and "Gemido" in p for p in problems), problems
    assert any(p.startswith("entries:") and "Gemido" in p for p in problems), problems


def test_a_tag_with_an_unclosed_single_quote_a_lt_and_no_end_are_reported() -> None:
    assert len(pdf_parts_check.quotes_balanced("<p><a href='x>text</a></p>")) == 1
    assert len(pdf_parts_check.quotes_balanced('<p class="a" <b>x</b></p>')) == 1
    assert len(pdf_parts_check.quotes_balanced("<p>text <a href=")) == 1
    # a `>` in text, in a selector, in a comment and an attribute that has the other kind of quote inside are fine
    assert pdf_parts_check.quotes_balanced("<p>3 > 2 and 2 < 3 <!-- <a href=\"x> --> <a title=\"it's\" href='say \"hi\"'>x</a></p><style>a > b { content: \"<\" }</style>") == []


def test_a_list_link_to_an_id_defined_twice_missing_or_another_word_fails() -> None:
    twice = GOOD.replace('<h2 id="es-419-time">Tiempo</h2>', '<h2 id="es-419-name">Tiempo</h2>')
    assert any("defined 2 times" in p for p in pdf_parts_check.look_link_targets(twice))
    missing = GOOD.replace('<h2 id="es-419-name">Nombre, nombres</h2>', '<h2>Nombre, nombres</h2>')
    assert any("no entry has" in p and "Nombre" in p for p in pdf_parts_check.look_link_targets(missing))
    other = GOOD.replace('<a href="#es-419-name">Nombre</a>', '<a href="#es-419-time">Nombre</a>')
    assert any("goes to the entry 'Tiempo'" in p for p in pdf_parts_check.look_link_targets(other))


def test_the_alternates_accents_and_case_of_a_title_are_accepted() -> None:
    html = HEAD + '<p class="tw-list"><a href="#es-419-p">PARABOLA</a></p>\n<h2 id="es-419-p">Parábola, parábolas</h2>\n</body></html>'
    assert pdf_parts_check.check(html) == []


def test_an_id_with_white_space_is_reported_and_use_links_are_not_asked() -> None:
    spaced = GOOD.replace('es-419-groan--3-', 'es-419-groan (3)')
    assert any("white space" in p for p in pdf_parts_check.look_link_targets(spaced))
    uses = GOOD.replace("</body>", '<p class="tw-list"><a href="#use-es-419-luk-1-name">Nombre</a></p></body>')
    assert pdf_parts_check.look_link_targets(uses) == []


def test_an_entry_the_look_lost_is_reported_by_its_text() -> None:
    lost = GOOD.replace('<h2 id="es-419-time">Tiempo</h2>\n<p>El tiempo es ...</p>\n', "")
    problems = pdf_parts_check.entries_present(lost, WEB)
    assert problems == ["the entry 'Tiempo' of the web HTML is not an entry of the look's HTML"]


def test_main_reads_files_and_exits_one_on_the_old_bug(tmp_path: Path) -> None:
    good, web = tmp_path / "look.html", tmp_path / "web.html"
    good.write_text(GOOD, encoding="utf-8")
    web.write_text(WEB, encoding="utf-8")
    assert pdf_parts_check.main([str(good), str(web)]) == 0
    good.write_text(GOOD.replace('<h2 id="es-419-groan--3-">Gemido</h2>', '<h2 id="es-419-groan>Gemido</h2>'), encoding="utf-8")
    assert pdf_parts_check.main([str(good), str(web)]) == 1


def test_the_web_htmls_lists_are_read_too_and_a_wrong_link_there_fails() -> None:
    # the web HTML (before the look) writes a list as `<span id='use-...'><a href='#id'>word</a></span>` runs, not as `p.tw-list`: the reader once read none of them and the check passed on nothing
    web = (
        "<p><span id='use-xx-luk-1-name'><a href='#xx-name'>Nombre</a></span>, <span id='use-xx-luk-1-time'><a href='#xx-time'>Tiempo</a></span></p>\n"
        "<h3 id=\"xx-name\">Nombre</h3>\n<h3 id=\"xx-time\">Tiempo</h3>\n"
    )
    assert docx_check.tw_html_counts(web) == (2, 2)
    assert docx_check.tw_link_targets_html(web) == []
    wrong = web.replace("href='#xx-time'", "href='#xx-name'")
    assert docx_check.tw_link_targets_html(wrong) == ["the link 'Tiempo' goes to the entry 'Nombre'"]


def test_job_parts_html_joins_the_parts_of_a_kept_job(tmp_path: Path) -> None:
    job = tmp_path / "x.docx-job.json"
    job.write_text(json.dumps({"parts": [{"content": GOOD_PART_A}, {"content": GOOD_PART_B}, {"other": 1}]}), encoding="utf-8")
    assert pdf_parts_check.job_parts_html(job) == GOOD_PART_A + GOOD_PART_B
