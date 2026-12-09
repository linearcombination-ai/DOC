"""The PDF's look: the same description of the document as the docx, written as one HTML document with one stylesheet.

The docx's styles and the PDF's CSS come from one table (`docx/profile_look.py`, `style_table.css`); this module adds what a page of PDF needs that
a Word style table does not say: the front matter (title strings, license), the running header and footer (the docx's header part and footer part:
"book, resource, chapter" and "Page n of N"), the drop-cap chapter number, list reset rules. The body is the core's proposed-look markup
(`h1.resource-title`, `h4.tn-note`, `p.indented`, ...), the same the docx generator reads, so a paragraph has the same style in both.

The HTML output of a request (`format` html) is not made here: it keeps DOC's own markup and CSS (the PDF engine renders the HTML file the shell wrote; the shell asks for this look only for the PDF).
mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import base64
import html
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "docx"))
import base_docx  # noqa: E402
from profile_look import LOOK  # noqa: E402
from style_table import css as style_css  # noqa: E402

MEDIA = Path(__file__).parent / "docx" / "media"


def css_string(text: str) -> str:
    """A CSS string literal (double quotes) for text."""
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", " ") + '"'


GENERATED_BOX_IN = 2.45  # width of the two bottom side boxes when the page carries the "Generated on" line (both equal: "Page n of N" stays centred)
GENERATED_PT = 10  # its size, as in the STET and Passages footers


def page_css(book: str, generated_on: str | None = None) -> str:
    """The margin boxes of the docx's header and footer. Header (`Header` style: Normal text, 12 pt): book, resource, chapter at the left, centre and right
    of the line 0.5 in from the page edge (`w:header`). The resource is the one in force where the page *starts* (`string(resource, start)`, the same rule
    as the docx's per-resource header parts), the chapter is the first chapter number on the page, else the last before it (Word's STYLEREF). The first body page has no earlier page
    to take the resource from, so the headings that open the body set nothing (`h1.title-lead`) and an empty span at the end of the front matter sets it (`span.resource-preset`,
    `lead_titles`): the last title of the run, as the docx's `plan_sections` labels it.
    Footer: the logo at the left and "Page n of N" centred, 0.5 in from the bottom edge (`w:footer`). With `generated_on` (the line as printed) the right box carries it, 10 pt,
    aligned to the right edge: the Word footer's right tab stop; the two side boxes are then both 2.45 in wide so the page number stays on the centre line."""
    pg = LOOK.page
    top_pad = pg.header_in
    bottom_pad = pg.footer_in
    logo = base64.b64encode((MEDIA / "image2.png").read_bytes()).decode("ascii")
    # the logo is anchored in the footer paragraph (wp:anchor, 1100667 x 266223 EMU = 1.2 x 0.29 in, 0.03 in below the paragraph's top), behind the text
    logo_top = (pg.bottom_in - pg.footer_in) * 72 - 16.4 + 2.25
    box = "vertical-align: {va}; padding-{side}: {pad}in; font-family: '{font}'; font-size: {size}pt; color: #000;"
    head = box.format(va="top", side="top", pad=top_pad, font=LOOK.font, size=LOOK.size_pt)
    foot = box.format(va="bottom", side="bottom", pad=bottom_pad, font=LOOK.font, size=LOOK.size_pt)
    if generated_on is None:
        side_w, end_box = "1.3", '  @bottom-right { content: ""; width: 1.3in; }'
    else:
        small = foot.replace(f"font-size: {LOOK.size_pt}pt;", f"font-size: {GENERATED_PT}pt;")
        side_w = str(GENERATED_BOX_IN)
        end_box = f"  @bottom-right {{ content: {css_string(generated_on)}; width: {GENERATED_BOX_IN}in; text-align: right; {small} }}"
    return "\n".join(
        [
            f"body {{ string-set: book {css_string(book)}; }}",
            "h1.resource-title { string-set: resource content(); }",
            # the headings that open the body set nothing; the first page's resource is set on the last front page by the preset (`lead_titles`)
            "h1.title-lead { string-set: booktitle content(); }",
            "span.resource-preset { display: block; height: 0; overflow: hidden; visibility: hidden; string-set: resource content(); }",
            "p.ulb-chapter-num { string-set: chapter content(); }",
            "@page {",
            f"  @top-left {{ content: string(book); {head} }}",
            f"  @top-center {{ content: string(resource, start); {head} }}",
            f"  @top-right {{ content: string(chapter, first); {head} }}",
            f'  @bottom-left {{ content: ""; width: {side_w}in; background: url("data:image/png;base64,{logo}") no-repeat 0 {logo_top:.1f}pt / 1.2in auto; }}',
            f'  @bottom-center {{ content: "Page " counter(page) " of " counter(pages); {foot} }}',
            end_box,
            "}",
            # the front matter has no running header or footer text of its own (the docx's first section: an empty header, the logo footer)
            "@page front { @top-left { content: none; } @top-center { content: none; } @top-right { content: none; }"
            '  @bottom-center { content: none; } }',
            "div.front { page: front; }",
        ]
    )


def look_css() -> str:
    """Rules that only exist on the PDF side: they translate a Word behaviour the table cannot say (a drop cap frame, the empty "Line space" paragraph,
    a numbered or bulleted paragraph, a link, the cover page) and carry the same values as the docx."""
    st = {s.id: s for s in LOOK.styles}
    chapter = st["UlbChapterNumber"]
    line_space = st["LineSpace"]
    assert chapter.size_pt is not None and chapter.line is not None and line_space.line is not None
    return "\n".join(
        [
            # List Number 2/3, List Bullet 3: the text starts at the style's left indent (the style's `margin-left`, from the table); the marker hangs
            # 0.25 in before it (w:hanging 360), as the numbering definition has it
            "ul, ol { margin: 0; padding: 0; counter-reset: item; }",
            "li { list-style: none; position: relative; counter-increment: item; }",
            "ol > li::before { content: counter(item) '.'; position: absolute; left: -0.25in; }",
            "ul > li::before { content: '\\2022'; position: absolute; left: -0.25in; }",
            # "Line space": an empty paragraph that is one exact line high
            f"p.line-space {{ height: {line_space.line[1]}pt; }}",
            # the chapter number is a two-line drop cap (framePr dropCap lines=2, hSpace 72 twips = 0.05 in): a float as high as two lines of text
            f"p.ulb-chapter-num {{ float: left; margin-right: 0.05in; height: {2 * 15.0}pt; }}",
            # links: black and underlined (PlainHyperlink)
            "a { color: #000; text-decoration: underline; }",
            # a cross-reference link (a reference to another note, a Translation Words link in a note) carries no underline and no colour: the print stays clean
            "a.doc-xref, a.doc-xref:visited { color: inherit; text-decoration: none; }",
            "div.front { break-after: page; }",
            "p.license { font-size: 10pt; margin: 0; padding: 0; }",
            "p.license-pad { margin: 0; height: 12pt; }",
        ]
    )


TITLE_OPEN = '<h1 class="resource-title">'
TITLE_CLOSE = "</h1>"


def _gap_has_text(gap: str) -> bool:
    """True when the HTML between two headings holds text: anything but tags, white space and `&nbsp;` (an empty `p.line-space`, the wrappers of a part)."""
    return bool(re.sub(r"<[^>]*>", "", gap).replace("&nbsp;", "").strip())


def lead_titles(body: str) -> tuple[str, str] | None:
    """The headings that open the body, as the docx's `plan_sections` takes them: titles that follow each other with nothing but empty paragraphs between (a book
    name, then the resource title) are one run, and the page's running header names the *last* of them. Returns the body with the class `title-lead` added to each
    heading of the run (they set no resource themselves) and the last heading's inner HTML (the front matter's preset of the resource); `None` when the body does
    not start with a heading.

    Why: a string set by a heading on the page is not the page's `string(resource, start)` for Prince (the value the page was entered with; nothing had set it before
    page 3, so the header's centre was empty on the first body page) and is the *first* heading's for WeasyPrint (the book name was shown twice). The preset is set
    on the last front page, where both engines carry it over, and the headings of the run no longer replace it."""
    out: list[str] = []
    pos = 0
    last: str | None = None
    while (start := body.find(TITLE_OPEN, pos)) != -1:
        if _gap_has_text(body[pos:start]):
            break
        inner_at = start + len(TITLE_OPEN)
        close = body.find(TITLE_CLOSE, inner_at)
        if close == -1:
            break
        out.append(body[pos:start])
        last = body[inner_at:close]
        out.append(f'<h1 class="resource-title title-lead">{last}{TITLE_CLOSE}')
        pos = close + len(TITLE_CLOSE)
    if last is None:
        return None
    out.append(body[pos:])
    return "".join(out), last


def front_matter(title1: str, title2: str, year: int, preset: str | None = None) -> str:
    """The cover and license pages as the docx has them: the two language strings as `Title` paragraphs, the license block in `License Text` (10 pt). With `preset`
    (the inner HTML of a heading) an empty, hidden span at the end of the last front page sets the resource the first body page's running header names."""
    out = ['<div class="front">']
    for text in (title1, title2):
        if text:
            out.append(f'<h1 class="title">{html.escape(text)}</h1>')
    out.append(f'<p class="license" style="break-before: page">©{year} Wycliffe Associates</p>')
    for text, _bullet in base_docx.LICENSE:
        if not text:
            out.append('<p class="license-pad"></p>')
            continue
        lead, _, rest = text.partition("|")
        if rest:
            out.append(f'<p class="license"><b>{html.escape(lead)}</b>{html.escape(rest)}</p>')
        else:
            out.append(f'<p class="license">{html.escape(text)}</p>')
    if preset is not None:
        out.append(f'<span class="resource-preset">{preset}</span>')
    out.append("</div>")
    return "\n".join(out)


def pdf_document(body: str, book: str, title1: str, title2: str, year: int, generated_on: str | None = None) -> str:
    """The whole PDF source: front matter, then the parts. `body` is the core's own HTML (already escaped by the core)."""
    title = html.escape(f"{title1} {title2}".strip())
    sheets = [style_css(LOOK), look_css(), page_css(book, generated_on)]
    if 'class="verse-notice"' in body:
        # the notice for a language with no verse text: the bridge note's quiet look in italic (a document without it has no such rule)
        sheets.append("p.verse-notice { font-style: italic; font-size: 9pt; color: #767676; }")
    style = "\n".join(sheets)
    lead = lead_titles(body)
    if lead is not None:
        body = lead[0]
    return f'<!doctype html>\n<html><head><meta charset="utf-8"><meta name="author" content="DOC"><title>{title}</title><style>{style}</style></head><body>{front_matter(title1, title2, year, lead[1] if lead is not None else None)}{body}</body></html>\n'
