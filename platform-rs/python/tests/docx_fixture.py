"""Parts of a two-language document (ceb, then en; Luke; every resource type), in the shape the core hands the docx writer (the
"proposed look": `h1.resource-title`, `p.line-space` before every title but the first). Built in code so the tests need no network.
mypy --strict clean, no typing.Any."""

from __future__ import annotations

LINK_TW = "https://bibleineverylanguage.org/resources/languages/{lang}?resource-type=tw"


def part(content: str) -> dict[str, object]:
    return {"content": content, "is_rtl": False, "contained_in_two_column_section": False, "add_page_break": False, "use_section_visual_separator": False}


def language(lang: str, resources: list[str], leading_intro: bool) -> list[dict[str, object]]:
    """One language: optionally a part before the first resource title (an introduction), then each resource under its own title."""
    out: list[dict[str, object]] = []
    if leading_intro:
        out.append(part("<h2>Introduction</h2>\n<p>Words before any resource title.</p>"))
    for n, res in enumerate(resources):
        if out:
            out.append(part('<p class="line-space"></p>'))
        out.append(part(f'<h1 class="resource-title">{res}</h1>'))
        if res == "Unlocked Literal Bible":
            for ch in (1, 2, 3):
                out.append(part(f'<p class="ulb-chapter-num">{ch}</p>\n<p class="ulb-text"><sup>1</sup>Text of {lang} chapter {ch}. ' + "More words. " * 40 + "</p>"))
        elif res == "Translation Notes":
            out.append(part(f'<h2 class="tn-verse-ref">Luke 1:1</h2>\n<h4 class="tn-note">Note</h4>\n<p>See <a href="#{lang}-adam">Adam</a> and '
                            f'<a href="{LINK_TW.format(lang=lang)}">all words</a>. ' + "Note text. " * 30 + "</p>"))
        elif res == "Translation Words":
            for w in ("adam", "eve"):
                out.append(part(f'<h3 id="{lang}-{w}">{w}</h3>\n<p>Definition of {w}, see <a href="#{lang}-eve">Eve</a> and <a href="#{lang}-missing">nowhere</a>. ' + "Words. " * 30 + "</p>"))
        else:
            out.append(part(f"<p>{res} text for {lang} {n}. " + "Text. " * 30 + "</p>"))
    return out


RESOURCES = ["Unlocked Literal Bible", "Translation Notes", "Translation Questions", "Translation Words", "Bible Commentary"]


def two_languages() -> list[dict[str, object]]:
    return language("ceb", RESOURCES, leading_intro=True) + [part('<p class="line-space"></p>')] + language("en", RESOURCES, leading_intro=False)
