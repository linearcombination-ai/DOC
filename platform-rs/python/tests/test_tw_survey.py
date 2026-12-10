"""`ci/tw_survey.py`: the survey of the Translation Words repositories reads file names and titles and says what the entry-id rule has to handle. Built on directories made in code (no network):
the shapes of es-419's real articles (`groan (3).md`), the HTML-special and markdown titles, two stems with one id, an article with no title. Run from platform-rs: `python -m pytest python/tests`.
mypy --strict clean, no typing.Any."""

from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "ci"))
import tw_survey  # noqa: E402


def repo(root: Path, files: dict[str, str | bytes]) -> Path:
    for rel, content in files.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(content, bytes):
            path.write_bytes(content)
        else:
            path.write_text(content, encoding="utf-8")
    return root


def test_entry_stem_id_is_the_rust_rule() -> None:
    assert tw_survey.entry_stem_id("abomination") == "abomination"
    assert tw_survey.entry_stem_id("groan (3)") == "groan--3-"
    assert tw_survey.entry_stem_id("ox (animal)") == "ox--animal-"
    assert tw_survey.entry_stem_id("a.b_c-d") == "a.b_c-d"
    assert tw_survey.entry_stem_id("año") == "año"
    assert tw_survey.entry_stem_id('say"it') == "say-it"


def test_localized_word_is_the_platforms_title() -> None:
    assert tw_survey.localized_word("# Gemido\n\ntext") == "Gemido"
    assert tw_survey.localized_word("# groan, groaning\n") == "groan"
    assert tw_survey.localized_word('# "Comillas"\n') == 'Comillas"'
    assert tw_survey.localized_word("no heading\n") == ""
    assert tw_survey.localized_word("#\n") == ""
    assert tw_survey.localized_word("# Pan & Vino\r\n") == "Pan & Vino"


def test_a_plain_repository_is_ok(tmp_path: Path) -> None:
    r = repo(tmp_path, {"bible/kt/god.md": "# God\n", "bible/names/abel.md": "# Abel\n", "bible/other/ox.md": "# ox, oxen\n"})
    s = tw_survey.survey_dir("xx", r)
    assert (s.articles, s.verdict()) == (3, "OK")


def test_the_es_419_shapes_are_odd_not_failing(tmp_path: Path) -> None:
    r = repo(tmp_path, {"bible/other/groan (3).md": "# Gemido\n", "bible/other/groan.md": "# Gemir\n", "bible/kt/pagan (4).md": "# Pagano\n", "bible/other/ñandú.md": "# Ñandú\n"})
    s = tw_survey.survey_dir("es-419", r)
    assert s.verdict() == "ODD"
    assert sorted(s.sanitised) == ["groan (3) -> groan--3-", "pagan (4) -> pagan--4-"]
    assert s.collisions == [] and s.non_ascii_names == 1

    assert all("space, bracket" in o for o in s.odd_names)


def test_two_stems_with_one_id_fail(tmp_path: Path) -> None:
    r = repo(tmp_path, {"bible/other/a b.md": "# One\n", "bible/other/a-b.md": "# Two\n"})
    s = tw_survey.survey_dir("xx", r)
    assert s.verdict() == "FAIL"
    assert s.collisions == ["a-b: other/a b.md, other/a-b.md"]


def test_the_same_stem_in_two_folders_is_one_id_twice(tmp_path: Path) -> None:
    r = repo(tmp_path, {"bible/kt/faith.md": "# Faith\n", "bible/other/faith.md": "# Faith again\n"})
    assert tw_survey.survey_dir("xx", r).verdict() == "FAIL"


def test_titles_with_special_characters_missing_titles_and_duplicates(tmp_path: Path) -> None:
    r = repo(
        tmp_path,
        {
            "bible/other/pan.md": "# Pan & Vino\n",
            "bible/other/quote.md": '# Say "hi"\n',
            "bible/other/star.md": "# *Star*\n",
            "bible/other/none.md": "no title here\n",
            "bible/other/d1.md": "# Same\n",
            "bible/other/d2.md": "# Same\n",
            "bible/other/Case.md": "# Upper\n",
            "bible/other/case.md": "# Lower\n",
            "bible/other/bad.md": b"# \xff\xfe\n",
        },
    )
    s = tw_survey.survey_dir("xx", r)
    assert s.verdict() == "ODD"
    assert len(s.html_titles) == 2 and len(s.markdown_titles) == 1
    assert s.no_title == ["other/none.md"]
    assert len(s.duplicate_titles) == 1 and s.duplicate_titles[0].startswith("Same: ")
    assert s.case_only == ["Case, case"]
    assert s.not_utf8 == ["other/bad.md"]


def test_a_later_heading_that_begins_with_the_title_gets_the_id_again(tmp_path: Path) -> None:
    r = repo(
        tmp_path,
        {
            "bible/kt/joy.md": "# joy, joyful\n\ntext\n\n# joyfully\n\nmore\n",
            "bible/kt/other.md": "# other\n\ntext\n\n# something else\n",
            "bible/kt/fenced.md": "# fenced\n\n```\n# fenced again\n```\n",
            "bible/kt/sub.md": "# sub\n\n## sub heading\n",
            "bible/kt/h3.md": "# raise, raised\n\ntext\n\n### raised again\n\n#### raise up\n",
            "bible/kt/amp.md": "# Pan & Vino\n\n# Pan & Vino blanco\n",
        },
    )
    s = tw_survey.survey_dir("xx", r)
    assert s.repeated_headings == ["kt/amp.md: Pan & Vino blanco", "kt/h3.md: raised again", "kt/joy.md: joyfully"]
    assert s.extra_headings == ["kt/amp.md (2 top-level headings)", "kt/joy.md (2 top-level headings)", "kt/other.md (2 top-level headings)"]
    assert s.verdict() == "ODD"
    only_second = repo(tmp_path / "b", {"bible/kt/other.md": "# other\n\n# something else\n"})
    assert tw_survey.survey_dir("xx", only_second).verdict() == "OK", "a second heading alone is information"
    assert tw_survey.top_headings("# a\n# b\n# c\n") == 3


def test_duplicate_titles_alone_are_information_not_odd(tmp_path: Path) -> None:
    r = repo(tmp_path, {"bible/other/philip.md": "# Philip\n", "bible/names/philiptheapostle.md": "# Philip\n", "bible/kt/god.md": "# God\n"})
    s = tw_survey.survey_dir("xx", r)
    assert (len(s.duplicate_titles), s.verdict()) == (1, "OK")


def test_a_repository_with_no_articles_is_not_ok(tmp_path: Path) -> None:
    r = repo(tmp_path, {"README.md": "x"})
    s = tw_survey.survey_dir("xx", r)
    assert s.verdict() == "NO ARTICLES"


def test_catalog_rows_keep_translation_words_only() -> None:
    answer = {
        "data": {
            "git_repo": [
                {"repo_url": "https://h/WA-Catalog/es-419_tw", "content": {"resource_type": "tw", "language": {"ietf_code": "es-419"}}},
                {"repo_url": "https://h/WA-Catalog/es-419_tn", "content": {"resource_type": "tn", "language": {"ietf_code": "es-419"}}},
                {"repo_url": "https://h/WA-Catalog/en_tw", "content": {"resource_type": "tw", "language": {"ietf_code": "en"}}},
                {"repo_url": None, "content": {"resource_type": "tw", "language": {"ietf_code": "zz"}}},
            ]
        }
    }
    assert tw_survey.catalog_rows(answer) == [("en", "https://h/WA-Catalog/en_tw"), ("es-419", "https://h/WA-Catalog/es-419_tw")]


def test_the_committed_list_of_languages_is_the_fallback() -> None:
    rows = tw_survey.languages_with_content()
    assert len(rows) > 500
    assert ("en", f"{tw_survey.CONTENT_HOST}/en_tw") in rows


def test_the_link_check_runs_on_the_most_unusual_languages_not_already_checked_and_the_big_ones_that_were_reached(tmp_path: Path) -> None:
    sanitised = repo(tmp_path / "a", {"bible/other/groan (3).md": "# Gemido\n"})
    plain = repo(tmp_path / "b", {"bible/other/ox.md": "# ox\n"})
    clash = repo(tmp_path / "c", {"bible/kt/faith.md": "# Faith\n", "bible/other/faith.md": "# Faith\n"})
    quote = repo(tmp_path / "d", {"bible/other/q.md": '# Say "hi"\n'})
    nothing = repo(tmp_path / "e", {"bible/other/n.md": "no title\n"})
    surveys = [
        tw_survey.survey_dir("es-419", sanitised),
        tw_survey.survey_dir("fr", plain),
        tw_survey.LangSurvey("ru", status="not reached"),
        tw_survey.survey_dir("hi", clash),
        tw_survey.survey_dir("ilo", quote),
        tw_survey.survey_dir("ta", nothing),
        tw_survey.survey_dir("th", sanitised),
    ]
    # the order of the odd ones: the id collision, the stem made safe, the title with a quote, the missing title
    assert tw_survey.select_for_link_check(surveys, ["pt-br", "fr", "ru"], odd=3, known=["es-419"]) == ["hi", "th", "ilo", "fr"]
    assert tw_survey.select_for_link_check(surveys, [], odd=1) == ["hi"]
    assert tw_survey.select_for_link_check(surveys, ["fr"], odd=0) == ["fr"]


def test_main_from_directories_writes_the_table_and_the_selection(tmp_path: Path) -> None:
    root = tmp_path / "clones"
    repo(root / "es-419", {"bible/other/groan (3).md": "# Gemido\n", "bible/kt/god.md": "# Dios\n"})
    repo(root / "en", {"bible/kt/god.md": "# God\n"})
    out = tmp_path / "out"
    assert tw_survey.main(["--out", str(out), "--from-dir", str(root), "--also", "en", "--known", ""]) == 0
    md = (out / "tw-survey.md").read_text(encoding="utf-8")
    assert "| es-419 | 2 | 1 | 0 |" in md and "| ODD |" in md and "| en | 1 | 0 | 0 |" in md
    assert "groan (3) -> groan--3-" in md
    assert (out / "selected-languages.txt").read_text(encoding="utf-8") == "es-419,en"
    data = json.loads((out / "tw-survey.json").read_text(encoding="utf-8"))
    assert data["selected"] == ["es-419", "en"] and [x["verdict"] for x in data["languages"]] == ["OK", "ODD"]
    # a failing language fails the run
    repo(root / "xx", {"bible/other/a b.md": "# One\n", "bible/other/a-b.md": "# Two\n"})
    assert tw_survey.main(["--out", str(out), "--from-dir", str(root)]) == 1
