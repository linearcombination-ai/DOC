"""The running header, page by page (item 9): what the old header showed, what the new one shows, and whether either names a resource before its
first page in that language.

Inputs are plain data so this is testable without Word or LibreOffice: the Heading 1 titles of the document in order, the page each is on (found in
the pages' text by `locate_titles`), and, for the new header, the header line of each page as LibreOffice rendered it.

`word_styleref` is Word's rule for the field the old header used, `STYLEREF "heading 1"` (Microsoft's documentation: the first paragraph in the style on
the current page; if there is none, search from the top of the page BACKWARDS to the start of the document, then FORWARDS from the bottom of the
page). That rule, applied to the real document's pagination, is the reproduction of the captain's observation; it is a model of Word, not Word.

mypy --strict clean, no typing.Any.
"""

from __future__ import annotations


def locate_titles(titles: list[str], pages: list[list[str]]) -> list[int]:
    """The page (0-based) of each title in document order: scan forward over the pages' body lines (the first line of each page is its header)."""
    found: list[int] = []
    page = 0
    for title in titles:
        for p in range(page, len(pages)):
            if any(line.strip() == title for line in pages[p][1:]):
                found.append(p)
                page = p
                break
        else:
            found.append(page)  # not found: keep the position (the caller reports unmatched titles through the page numbers)
    return found


def word_styleref(titles: list[str], title_pages: list[int], n_pages: int) -> list[str]:
    """What STYLEREF "heading 1" shows on each page."""
    shown: list[str] = []
    for p in range(n_pages):
        on_page = [t for t, tp in zip(titles, title_pages, strict=True) if tp == p]
        before = [t for t, tp in zip(titles, title_pages, strict=True) if tp < p]
        after = [t for t, tp in zip(titles, title_pages, strict=True) if tp > p]
        shown.append(on_page[0] if on_page else before[-1] if before else after[0] if after else "")
    return shown


def word_section_header(titles: list[str], title_pages: list[int], pages: list[list[str]], labels: list[str] | None = None) -> list[str]:
    """What the new header shows on each page under Word's rule for headers of continuous sections: the section that begins the page, that is the
    resource of the last Heading 1 before the page, or the Heading 1 that opens the page (its first body line). INFERRED: a model of Word over LibreOffice's
    pagination (LibreOffice itself shows only the first section's header on every page, so its rendering cannot be used for this).
    `labels` (default: the titles themselves) is the resource each title's section is named after: a book-name title directly followed by the resource
    title shares that title's section, so it is labelled with the resource."""
    labels = labels if labels is not None else titles
    shown: list[str] = []
    for p, lines in enumerate(pages):
        opening = next((lab for t, lab, tp in zip(titles, labels, title_pages, strict=True) if tp == p and len(lines) > 1 and lines[1].strip() == t), "")
        before = [lab for lab, tp in zip(labels, title_pages, strict=True) if tp < p]
        shown.append(opening or (before[-1] if before else ""))
    return shown


def languages(titles: list[str]) -> list[int]:
    """The language run of each title: a title that already appeared in the current run starts the next language."""
    out: list[int] = []
    seen: set[str] = set()
    lang = 0
    for t in titles:
        if t in seen:
            lang += 1
            seen = set()
        seen.add(t)
        out.append(lang)
    return out


def split_languages(titles: list[str], first_only: set[str]) -> list[int]:
    """The language of each title when the first language has titles the second lacks (`first_only`, e.g. Translation Questions for ceb against en):
    the second language starts after the last of those. Titles repeat in every chapter of a by-chapter document, so `languages` cannot tell."""
    idx = [i for i, t in enumerate(titles) if t in first_only]
    boundary = idx[-1] + 1 if idx else len(titles)
    return [0 if i < boundary else 1 for i in range(len(titles))]


def first_pages(titles: list[str], title_pages: list[int], langs: list[int] | None = None) -> dict[tuple[int, str], int]:
    """(language run, title) -> the first page that title occurs on."""
    first: dict[tuple[int, str], int] = {}
    for lang, t, p in zip(langs if langs is not None else languages(titles), titles, title_pages, strict=True):
        first.setdefault((lang, t), p)
    return first


def page_language(p: int, titles: list[str], title_pages: list[int], langs: list[int] | None = None) -> int:
    langs = langs if langs is not None else languages(titles)
    before = [lang for lang, tp in zip(langs, title_pages, strict=True) if tp <= p]
    return before[-1] if before else 0


def early_reports(shown: list[str], titles: list[str], title_pages: list[int], langs: list[int] | None = None) -> list[tuple[int, str, int]]:
    """(page, title shown, the first page that title has in that page's language) for every page whose header names a resource before it occurs."""
    first = first_pages(titles, title_pages, langs)
    out: list[tuple[int, str, int]] = []
    for p, name in enumerate(shown):
        if not name:
            continue
        lang = page_language(p, titles, title_pages, langs)
        at = first.get((lang, name))
        if at is None or p < at:
            out.append((p, name, at if at is not None else -1))
    return out


def header_resource(line: str, known: list[str]) -> str:
    """The resource a page's header line names ('' when none): the known title found in it."""
    return next((t for t in sorted(known, key=len, reverse=True) if t in line), "")
