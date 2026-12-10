"""`ci/tw_survey.py`: the survey of the Translation Words repositories reads file names and titles and says what the entry-id rule has to handle. Built on directories made in code (no network):
the shapes of es-419's real articles (`groan (3).md`), the HTML-special and markdown titles, two stems with one id, an article with no title. Run from platform-rs: `python -m pytest python/tests`.
mypy --strict clean, no typing.Any."""

from __future__ import annotations

import json
import sys
from collections.abc import Iterable
from pathlib import Path

import pytest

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


def old_rule(paths: Iterable[str]) -> dict[str, str]:
    """The rule before the folders told apart: every entry is named by its stem, so two files of one stem have one id."""
    return {p: p.rsplit("/", 1)[-1].removesuffix(".md") for p in paths}


def test_the_names_of_the_entries_are_the_rusts_in_every_shared_case() -> None:
    fixture = json.loads((HERE.parent.parent / "crates" / "doc-interleave" / "tests" / "fixtures" / "entry_slugs.json").read_text(encoding="utf-8"))
    assert len(fixture["cases"]) >= 6
    for case in fixture["cases"]:
        assert tw_survey.entry_slugs(case["paths"]) == case["slugs"], case["name"]
        assert tw_survey.entry_slugs(reversed(case["paths"])) == case["slugs"], case["name"] + " (in the other order)"


def test_two_entries_that_still_have_one_id_fail(tmp_path: Path) -> None:
    """A real collision still fails: with the rule of the platform the two files below are told apart (the next test), so the survey is shown the old rule, which leaves them with one id."""
    r = repo(tmp_path, {"bible/kt/faith.md": "# Faith\n", "bible/other/faith.md": "# Faith again\n"})
    s = tw_survey.survey_dir("xx", r, slug_rule=old_rule)
    assert s.verdict() == "FAIL"
    assert s.collisions == ["faith: kt/faith.md, other/faith.md"]
    # and a rule that gives two entries one name by mistake (a name both files get) fails the same way
    both = tw_survey.survey_dir("xx", r, slug_rule=lambda paths: {p: "same" for p in paths})
    assert both.verdict() == "FAIL" and both.collisions == ["same: kt/faith.md, other/faith.md"]


def test_the_same_stem_in_two_folders_is_told_apart_not_a_failure(tmp_path: Path) -> None:
    """hi and ru: `kt/forsaken.md` and `other/forsaken.md` (two words) have two ids since the platform names the second by its folder, so the survey is green and says what it did."""
    r = repo(tmp_path, {"bible/kt/forsaken.md": "# Forsaken\n", "bible/other/forsaken.md": "# Abandon\n", "bible/kt/faith.md": "# Faith\n"})
    s = tw_survey.survey_dir("hi", r)
    assert s.collisions == [] and s.verdict() == "OK"
    assert s.told_apart == ["other/forsaken.md -> other-forsaken"]


def test_two_stems_with_one_id_after_the_safe_rule_are_told_apart_too(tmp_path: Path) -> None:
    r = repo(tmp_path, {"bible/other/a b.md": "# One\n", "bible/other/a-b.md": "# Two\n"})
    s = tw_survey.survey_dir("xx", r)
    assert s.collisions == [] and s.told_apart == ["other/a-b.md -> other-a-b"]
    assert tw_survey.survey_dir("xx", r, slug_rule=old_rule).collisions == ["a-b: other/a b.md, other/a-b.md"]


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


def test_a_later_heading_that_begins_with_the_title_is_information_since_only_the_first_has_the_id(tmp_path: Path) -> None:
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
    assert s.verdict() == "ODD" and len(s.html_titles) == 1, "only amp.md's `&` makes it odd"
    repeats_only = repo(tmp_path / "c", {"bible/kt/joy.md": "# joy, joyful\n\ntext\n\n# joyfully\n", "bible/kt/h3.md": "# raise\n\n### raised again\n"})
    assert tw_survey.survey_dir("xx", repeats_only).verdict() == "OK", "the id is written once now: a later heading that begins with the title is information"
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
    clash_old = tw_survey.survey_dir("hi", clash, slug_rule=old_rule)
    quote = repo(tmp_path / "d", {"bible/other/q.md": '# Say "hi"\n'})
    nothing = repo(tmp_path / "e", {"bible/other/n.md": "no title\n"})
    surveys = [
        tw_survey.survey_dir("es-419", sanitised),
        tw_survey.survey_dir("fr", plain),
        tw_survey.LangSurvey("ru", status="not reached"),
        clash_old,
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
    # two stems that are one id once made safe are told apart now, so the run is green and says so
    repo(root / "xx", {"bible/other/a b.md": "# One\n", "bible/other/a-b.md": "# Two\n"})
    assert tw_survey.main(["--out", str(out), "--from-dir", str(root)]) == 0
    assert "other/a-b.md -> other-a-b" in (out / "tw-survey.md").read_text(encoding="utf-8")


def test_a_failing_language_fails_the_run(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """Two entries with one id (here: the rule of the platform gone wrong, every entry named by its stem) make the survey exit 1, so the weekly job is red until it is fixed."""
    root = tmp_path / "clones"
    repo(root / "hi", {"bible/kt/forsaken.md": "# Forsaken\n", "bible/other/forsaken.md": "# Abandon\n"})
    out = tmp_path / "out"
    assert tw_survey.main(["--out", str(out), "--from-dir", str(root)]) == 0
    monkeypatch.setattr(tw_survey, "entry_slugs", old_rule)
    assert tw_survey.main(["--out", str(out), "--from-dir", str(root)]) == 1
    assert "| hi | 2 | 0 | 1 |" in (out / "tw-survey.md").read_text(encoding="utf-8") and "| FAIL |" in (out / "tw-survey.md").read_text(encoding="utf-8")
