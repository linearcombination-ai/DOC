"""Tests of `ci/gen_label_states.py` (the label drafts' states files) and `ci/draft_labels.py` (the helper that writes a language's label drafts) on the committed catalog.
mypy --strict clean, no typing.Any."""

from __future__ import annotations

import json
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "ci"))
import draft_labels as d  # noqa: E402
import gen_label_states as g  # noqa: E402

CATALOG = g.CATALOG


def english() -> dict[str, str]:
    return g.read_flat(CATALOG / "en.json")


def drafts() -> list[Path]:
    return [p for p in sorted((CATALOG / "draft").glob("*.json")) if not p.name.endswith(".states.json") and not g.is_inert(p)]


def test_every_committed_label_draft_has_the_states_file_the_english_gives() -> None:
    assert g.main([]) == 0
    assert len(drafts()) >= 6


def test_the_inert_drafts_are_the_stet_bridge_notes_beside_an_approved_catalog() -> None:
    inert = [p.stem for p in sorted((CATALOG / "draft").glob("*.json")) if not p.name.endswith(".states.json") and g.is_inert(p)]
    assert inert and all((CATALOG / f"{lang}.json").exists() for lang in inert)
    assert all(not (CATALOG / "draft" / f"{lang}.states.json").exists() for lang in inert)


def test_the_helper_finds_no_problem_in_any_committed_draft_and_writes_the_same_bytes(tmp_path: Path) -> None:
    for p in drafts():
        lang = p.stem
        translations = g.read_flat(p)
        assert d.check(lang, translations, english(), {}) == [], lang
    # feeding a draft back writes the files that are there, byte for byte
    work = tmp_path / "catalog"
    shutil.copytree(CATALOG / "draft", work / "draft")
    shutil.copy(CATALOG / "en.json", work / "en.json")
    fr = CATALOG / "draft" / "fr.json"
    assert d.main(["--lang", "fr", "--from", str(fr), "--catalog", str(work), "--write"]) == 0
    for name in ("fr.json", "fr.states.json"):
        assert (work / "draft" / name).read_bytes() == (CATALOG / "draft" / name).read_bytes(), name


def test_a_new_language_is_written_with_its_states_file(tmp_path: Path) -> None:
    work = tmp_path / "catalog"
    (work / "draft").mkdir(parents=True)
    shutil.copy(CATALOG / "en.json", work / "en.json")
    # a copy of a real draft under another code stands for a language drafted from scratch
    src = tmp_path / "xx.json"
    shutil.copy(CATALOG / "draft" / "nl.json", src)
    assert d.main(["--lang", "xx", "--from", str(src), "--catalog", str(work), "--write"]) == 0
    states = json.loads((work / "draft" / "xx.states.json").read_text(encoding="utf-8"))
    assert set(states) == d.group_ids(english()) and all(v["state"] == "draft" for v in states.values())
    assert states["doc_chapter_label"]["en"] == g.source_hash(english()["doc_chapter_label"])


def test_a_draft_with_a_mistake_is_refused() -> None:
    en = english()
    good = g.read_flat(CATALOG / "draft" / "fr.json")
    assert d.check("fr", good, en, {}) == []
    missing = {k: v for k, v in good.items() if k != "doc_chapter_label"}
    assert any("doc_chapter_label" in p and "missing" in p for p in d.check("fr", missing, en, {}))
    assert d.check("fr", missing, en, {"doc_chapter_label": good["doc_chapter_label"]}) == [], "an existing draft keeps what the input does not repeat"
    extra = {**good, "stet_header": "x"}
    assert any("stet_header" in p for p in d.check("fr", extra, en, {}))
    renamed = {**good, "doc_chapter_label": "Chapitre {nombre}"}
    assert any("doc_chapter_label" in p and "placeholders" in p or "uses" in p for p in d.check("fr", renamed, en, {}))
    empty = {**good, "doc_testament_old": "  "}
    assert any("empty" in p for p in d.check("fr", empty, en, {}))
    untranslated = {**good, **{k: en[k] for k in ("doc_testament_old", "doc_testament_new", "doc_testament_both", "doc_chapter_label", "passages_title")}}
    assert any("English text" in p for p in d.check("fr", untranslated, en, {}))


def test_a_draft_of_the_seven_bible_version_names_is_refused() -> None:
    # ayt, tbi, nav, blv, bpb, f10 and cuv stay as DOC gives them in every language: no draft carries them
    en = english()
    good = g.read_flat(CATALOG / "draft" / "fr.json")
    assert len(d.NEVER_DRAFTED) == 7 and all(i in en and i not in d.group_ids(en) for i in d.NEVER_DRAFTED)
    for i in d.NEVER_DRAFTED:
        assert i not in good
        assert any(i in p and "not an id" in p for p in d.check("fr", {**good, i: "x"}, en, {}))
