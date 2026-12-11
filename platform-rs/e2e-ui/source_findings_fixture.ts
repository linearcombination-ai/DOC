// A findings file with defects of the source text, in the shape the platform's backend writes them (`doc-usfm/src/source_findings.rs`, `record`): one record per (resource, book, code)
// with `origin: "source"`, the displayed `severity` capped at `warning`, the checker's own `source_severity` (here `error` for the unclosed note: it must still be shown as a
// Warning, never as a Problem), the count in the book, the chapters and up to three samples with their place; `message`/`detail` are the English sentence the backend wrote. The
// samples carry the source line, which the page does not show. Used by `l10n_web_test.ts` (the findings note on the result page).

export const SOURCE_FINDINGS = [
  {
    code: 'verse-number-glued',
    producer: 'doc/usfm',
    severity: 'warning',
    source_severity: 'warning',
    origin: 'source',
    lang: 'ceb',
    resource: 'ulb',
    repo: 'https://git.door43.org/x/ceb_ulb',
    book: 'jud',
    chapter: 1,
    line: 12,
    verse: 5,
    count: 12,
    chapters: [1, 2],
    samples: [
      { chapter: 1, verse: 5, line: 12, message: 'verse number 5 is written together with the word', text: '\\v 5Vaho' },
      { chapter: 1, verse: 9, line: 20, message: 'verse number 9 is written together with the word', text: '\\v 9Ug' },
      { chapter: 2, verse: 3, verse_last: 4, line: 30, message: 'verse number 3-4 is written together with the word', text: '\\v 3-4Ug' }
    ],
    message: 'verse-number-glued · JUD 1:5 · verse number 5 is written together with the word · 12 in this book',
    detail: 'verse-number-glued · JUD 1:5 · verse number 5 is written together with the word · 12 in this book',
    tool: { name: 'doc-usfm', version: '0.1.0' }
  },
  {
    code: 'unclosed-note',
    producer: 'kitchen/onion',
    severity: 'warning',
    source_severity: 'error',
    origin: 'source',
    lang: 'ceb',
    resource: 'ulb',
    repo: 'https://git.door43.org/x/ceb_ulb',
    book: 'jud',
    chapter: 1,
    line: 44,
    verse: 7,
    count: 1,
    chapters: [1],
    samples: [{ chapter: 1, verse: 7, line: 44, message: 'a footnote is opened and never closed', text: '\\f + \\ft some note' }],
    message: 'unclosed-note · JUD 1:7 · a footnote is opened and never closed',
    detail: 'unclosed-note · JUD 1:7 · a footnote is opened and never closed',
    tool: { name: 'scripture-kitchen', version: 'v0.1.24' }
  },
  {
    code: 'chapter-gap',
    producer: 'kitchen/onion',
    severity: 'warning',
    source_severity: 'warning',
    origin: 'source',
    lang: 'ceb',
    resource: 'ulb',
    book: 'jud',
    chapter: 3,
    line: 90,
    count: 1,
    chapters: [3],
    samples: [{ chapter: 3, line: 90, message: 'chapter 3 follows chapter 1', text: '\\c 3' }],
    message: 'chapter-gap · JUD 3 · chapter 3 follows chapter 1',
    detail: 'chapter-gap · JUD 3 · chapter 3 follows chapter 1',
    tool: { name: 'scripture-kitchen', version: 'v0.1.24' }
  }
]

/** A record of DOC's own, info only: a document with this alone has no note (details only). */
export const INFO_ONLY = [
  { code: 'no_verse_text_notice', severity: 'info', lang: 'gu', message: 'No Bible text is available for gu in the source catalog; the document says so in a note near its top' },
  { code: 'english_book_name_in_source', severity: 'info', lang: 'es-419', resource: 'tn', book: 'rom', count: 4, samples: ['Rom 12:18'], message: '4 reference(s) in the tn source text of es-419 are written with an English book name' }
]
