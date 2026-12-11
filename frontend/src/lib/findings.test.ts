// DOC's tests of the shared findings logic (`$kit/findings`, the kit's copy; the original is platform-rs/frontend-kit/src/findings.ts). The findings of a generated document: the file's shape, the grouping by who can act, the severity order, the plain-language message of each code, and the silent
// degradation (the Python stack writes no findings file: a missing file, a failed request and a broken body all mean "nothing to show", never an error).
import { describe, expect, it, vi } from 'vitest'
import doc from '$catalog/common/en.json'
import {
  FINDING_MESSAGES,
  OTHER_MESSAGE,
  bySeverity,
  displayedSeverity,
  fixHintSetting,
  groupFindings,
  groupOf,
  hasNote,
  isSourceText,
  messageIds,
  parseFindings,
  placeText,
  placesLine,
  subjectOf,
  worstSeverity,
  type DocFinding
} from '$kit/findings'
import { fetchFindings } from '$kit/findingsLoad'

const english = doc as Record<string, string>

/** Entries as the backend writes them: the pipeline's (`message`), the core's (`detail`, `chapter`, `resource`) and the notice of the English book names (`count`, `samples`). */
const FILE = [
  {
    code: 'no_verse_text_notice',
    severity: 'info',
    lang: 'gu',
    message: 'No Bible text is available for gu in the source catalog'
  },
  {
    code: 'usfm_not_found',
    severity: 'warning',
    lang: 'fr',
    book: 'jud',
    repo: 'https://git.door43.org/x/fr_ulb',
    message: 'x has no USFM file for jud'
  },
  {
    code: 'chapter_beyond_table',
    severity: 'warning',
    book: 'rev',
    chapter: 23,
    detail: 'static table says 22'
  },
  {
    code: 'repo_unavailable',
    severity: 'error',
    repo: 'fr_tn',
    detail: 'timeout after 3 attempt(s)'
  },
  {
    code: 'english_book_name_in_source',
    severity: 'info',
    lang: 'es-419',
    resource: 'tn',
    book: 'rom',
    count: 4,
    samples: ['Rom 12:18'],
    message: '4 reference(s)',
    detail: '4 reference(s) in the tn source text'
  }
]

describe('reading the file', () => {
  it("keeps the code, the severity, the machine fields and the backend's English text, `detail` before `message`", () => {
    const list = parseFindings(FILE)
    expect(list).toHaveLength(5)
    expect(list[0]).toMatchObject({
      code: 'no_verse_text_notice',
      severity: 'info',
      lang: 'gu',
      text: 'No Bible text is available for gu in the source catalog'
    })
    expect(list[1]).toMatchObject({ book: 'jud', repo: 'https://git.door43.org/x/fr_ulb' })
    expect(list[2]).toMatchObject({ chapter: 23, text: 'static table says 22' })
    expect(list[4].text).toBe('4 reference(s) in the tn source text') // `detail` wins, both are there
    expect(list[4].resource).toBe('tn')
  })

  it("reads the document's English-name fallback as a warning about the requester's document, with its language and book, in the words of the page", () => {
    const [f] = parseFindings([
      {
        code: 'name_fell_back_to_english',
        severity: 'warning',
        lang: 'id',
        book: 'luk',
        message: 'No name for this book in this language was found, so the English name is used.'
      }
    ])
    expect(f).toMatchObject({
      code: 'name_fell_back_to_english',
      severity: 'warning',
      lang: 'id',
      book: 'luk'
    })
    expect(FINDING_MESSAGES.name_fell_back_to_english.group).toBe('document')
    // plain words, no internal terms, and not "never"
    const shown = [
      FINDING_MESSAGES.name_fell_back_to_english.title,
      FINDING_MESSAGES.name_fell_back_to_english.explain
    ]
      .map((id) => english[id])
      .join(' ')
    expect(shown).not.toMatch(/kitchen|book list|never/i)
    expect(shown).toMatch(/English name is used/)
  })

  it('yields nothing for what is not the file: not a list, entries that are not objects or have no code', () => {
    for (const bad of [null, undefined, 3, 'text', {}, { code: 'x' }, true])
      expect(parseFindings(bad)).toEqual([])
    expect(parseFindings([])).toEqual([])
    expect(
      parseFindings([null, 7, 'x', [], {}, { severity: 'error' }, { code: '' }, { code: 12 }])
    ).toEqual([])
    // a good entry among bad ones is kept
    expect(
      parseFindings([null, { code: 'usfm_not_found', severity: 'info' }, 5]).map((f) => f.code)
    ).toEqual(['usfm_not_found'])
  })

  it('reads an unknown or missing severity as the quietest, and a missing text as empty', () => {
    const [a, b, c] = parseFindings([
      { code: 'a', severity: 'catastrophic' },
      { code: 'b' },
      { code: 'c', severity: 'error', detail: 7, message: '' }
    ])
    expect([a.severity, b.severity, c.severity]).toEqual(['info', 'info', 'error'])
    expect([a.text, b.text, c.text]).toEqual(['', '', ''])
  })

  it('does not take a chapter that is not a finite number', () => {
    const list = parseFindings([
      { code: 'a', chapter: '3' },
      { code: 'b', chapter: null },
      { code: 'c', chapter: 3 }
    ])
    expect(list.map((f) => f.chapter)).toEqual([undefined, undefined, 3])
  })
})

describe('silent degradation: no findings, no error', () => {
  const ok = (body: () => Promise<unknown>) => vi.fn().mockResolvedValue({ ok: true, json: body })

  it('is empty for no file (404, as the Python stack answers), a server error, a network failure', async () => {
    expect(
      await fetchFindings(
        'http://files/k.findings.json',
        vi.fn().mockResolvedValue({ ok: false, status: 404, json: async () => ({}) })
      )
    ).toEqual([])
    expect(
      await fetchFindings(
        'http://files/k.findings.json',
        vi.fn().mockResolvedValue({ ok: false, status: 500, json: async () => [{ code: 'x' }] })
      )
    ).toEqual([])
    expect(
      await fetchFindings(
        'http://files/k.findings.json',
        vi.fn().mockRejectedValue(new TypeError('Failed to fetch'))
      )
    ).toEqual([])
  })

  it('is empty for a body that is not JSON (an HTML page where the file should be), and for JSON that is not a list', async () => {
    expect(
      await fetchFindings(
        'u',
        ok(async () => Promise.reject(new SyntaxError('Unexpected token <')))
      )
    ).toEqual([])
    expect(
      await fetchFindings(
        'u',
        ok(async () => ({ error: 'nope' }))
      )
    ).toEqual([])
    expect(
      await fetchFindings(
        'u',
        ok(async () => 'text')
      )
    ).toEqual([])
    expect(
      await fetchFindings(
        'u',
        ok(async () => null)
      )
    ).toEqual([])
  })

  it('is empty for an empty list: a document with no findings shows nothing', async () => {
    expect(
      await fetchFindings(
        'u',
        ok(async () => [])
      )
    ).toEqual([])
  })

  it('never throws, whatever the request does (a fetch that throws synchronously, a response without json)', async () => {
    expect(
      await fetchFindings('u', () => {
        throw new Error('blocked')
      })
    ).toEqual([])
    expect(await fetchFindings('u', vi.fn().mockResolvedValue({ ok: true }))).toEqual([])
  })

  it('reads the list when the file is there, asking for the file uncached', async () => {
    const fetchStub = ok(async () => FILE)
    const list = await fetchFindings('http://files/k.findings.json', fetchStub)
    expect(list).toHaveLength(5)
    expect(fetchStub).toHaveBeenCalledWith('http://files/k.findings.json', { cache: 'no-store' })
  })
})

describe('who can act, and how bad', () => {
  const list = parseFindings(FILE)

  it('puts what the requester sees in "About your document" and the repositories in "About the source resources"', () => {
    const g = groupFindings(list)
    expect(g.document.map((f) => f.code)).toEqual([
      'usfm_not_found',
      'no_verse_text_notice',
      'english_book_name_in_source'
    ])
    expect(g.source.map((f) => f.code)).toEqual(['repo_unavailable', 'chapter_beyond_table'])
  })

  it("orders each group worst first, and keeps the file's order inside one severity", () => {
    expect(bySeverity(list).map((f) => f.code)).toEqual([
      'repo_unavailable', // error
      'usfm_not_found', // warnings, in file order
      'chapter_beyond_table',
      'no_verse_text_notice', // info, in file order
      'english_book_name_in_source'
    ])
    const g = groupFindings(list)
    expect(g.document.map((f) => f.severity)).toEqual(['warning', 'info', 'info'])
    expect(g.source.map((f) => f.severity)).toEqual(['error', 'warning'])
  })

  it('knows the worst severity (it decides how loud the note is) and has none for no findings', () => {
    expect(worstSeverity(list)).toBe('error')
    expect(worstSeverity(list.filter((f) => f.severity !== 'error'))).toBe('warning')
    expect(worstSeverity(list.filter((f) => f.severity === 'info'))).toBe('info')
    expect(worstSeverity([])).toBeNull()
  })

  it("puts a code it does not know in the requester's group, under the generic message, so nothing unknown is hidden", () => {
    const [f] = parseFindings([
      { code: 'a_code_from_the_future', severity: 'warning', message: 'something new' }
    ])
    expect(groupOf(f)).toBe('document')
    expect(messageIds(f)).toEqual({
      title: OTHER_MESSAGE.title,
      explain: OTHER_MESSAGE.explain,
      known: false
    })
    expect(f.text).toBe('something new')
  })

  it('does not mutate the list it is given', () => {
    const before = list.map((f) => f.code)
    groupFindings(list)
    bySeverity(list)
    expect(list.map((f) => f.code)).toEqual(before)
  })

  it('lists the machine fields in the order a technical reader scans them', () => {
    expect(subjectOf(list[1])).toEqual(['fr', 'jud', 'https://git.door43.org/x/fr_ulb'])
    expect(subjectOf(list[2])).toEqual(['rev', '23'])
    expect(subjectOf(list[4])).toEqual(['es-419', 'rom', 'tn'])
    expect(subjectOf({ code: 'x', severity: 'info', text: '' } as DocFinding)).toEqual([])
  })
})

describe('the plain-language messages of the codes', () => {
  it('every code of the table has a title and a one-line explanation in the English catalog, and the two differ', () => {
    for (const [code, m] of Object.entries(FINDING_MESSAGES)) {
      expect(english[m.title], `${code} title`).toBeTruthy()
      expect(english[m.explain], `${code} explanation`).toBeTruthy()
      expect(english[m.title]).not.toBe(english[m.explain])
      expect(english[m.title], `${code} title is short`).not.toMatch(/[.\n]/)
      expect(english[m.explain], `${code} explanation is one line`).not.toMatch(/\n/)
    }
    expect(english[OTHER_MESSAGE.title]).toBeTruthy()
    expect(english[OTHER_MESSAGE.explain]).toBeTruthy()
  })

  it('the book name from the shared names list is no finding any more (captain, 2026-12-08): no code, no message', () => {
    expect(FINDING_MESSAGES['name_from_kitchen']).toBeUndefined()
    expect(Object.keys(english).filter((id) => id.includes('name_from_kitchen'))).toEqual([])
  })

  it('every finding message of the English catalog is used by a code (or is the generic one)', () => {
    const used = new Set<string>([OTHER_MESSAGE.title, OTHER_MESSAGE.explain])
    for (const m of Object.values(FINDING_MESSAGES)) {
      used.add(m.title)
      used.add(m.explain)
    }
    const finding = Object.keys(english).filter((id) => id.startsWith('common_finding_'))
    expect(finding.filter((id) => !used.has(id))).toEqual([])
  })

  it('the codes the pipeline writes into a findings file each have a message', () => {
    // the document-level codes of doc-jobs (pipeline.rs, labeler.rs) and of the core (doc-model FindingCode) that a requester or a maintainer can act on
    const pipeline = [
      'no_verse_text_notice',
      'labels_fell_back',
      'labels_used_draft',
      'english_book_name_in_source',
      'usfm_not_found',
      'resource_not_in_catalog',
      'html_no_verses',
      'pdf_engine_fallback',
      'email_in_doubt',
      'email_not_sent',
      // a language other than English whose book name is the English one: no resource of the language names the book and the shared names list has none
      'name_fell_back_to_english'
    ]
    for (const code of pipeline) expect(FINDING_MESSAGES[code], code).toBeDefined()
    // the resource-level codes of doc-contract that the /findings routes carry (a later page shows them)
    const contract = [
      'catalog_row_invalid',
      'catalog_served_stale',
      'repo_unavailable',
      'repo_served_stale',
      'repo_unreadable',
      'unknown_book_code',
      'name_fell_back_to_english',
      'name_looks_english',
      'manifest_unreadable'
    ]
    for (const code of contract) expect(FINDING_MESSAGES[code], code).toBeDefined()
  })

  it("splits as the design says: the requester's things in the document group, the maintainers' in the source group", () => {
    const doc = [
      'no_verse_text_notice',
      'name_fell_back_to_english',
      'labels_fell_back',
      'english_book_name_in_source',
      'usfm_not_found'
    ]
    const src = [
      'repo_unavailable',
      'repo_served_stale',
      'repo_unreadable',
      'catalog_row_invalid',
      'catalog_served_stale',
      'manifest_unreadable'
    ]
    for (const code of doc) expect(FINDING_MESSAGES[code].group, code).toBe('document')
    for (const code of src) expect(FINDING_MESSAGES[code].group, code).toBe('source')
  })

  it('the title and the explanation of a code carry no placeholder: book, chapter, verse, counts and samples stay in the English technical detail', () => {
    for (const [code, m] of Object.entries(FINDING_MESSAGES)) {
      for (const id of [m.title, m.explain]) expect(english[id], `${code} ${id}`).not.toMatch(/\{/)
    }
  })
})

/** The records of the source text checker as the backend writes them (`doc-usfm/src/source_findings.rs`): the capped `severity`, kitchen's `source_severity`, `origin`, `count`, up to three `samples`. */
const SOURCE_FILE = [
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
    count: 12,
    chapters: [1],
    samples: [
      { chapter: 1, verse: 5, line: 12, message: 'm', text: '\\v 5Vaho' },
      { chapter: 1, verse: 9, line: 20, message: 'm', text: '\\v 9Ug' },
      { chapter: 2, verse: 3, verse_last: 4, line: 30, message: 'm', text: '\\v 3-4Ug' }
    ],
    message: 'verse-number-glued · JUD 1:5 · glued · 12 in this book',
    detail: 'verse-number-glued · JUD 1:5 · glued · 12 in this book',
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
    book: 'jud',
    chapter: 3,
    verse: 7,
    count: 1,
    chapters: [3],
    samples: [{ chapter: 3, verse: 7, line: 4, message: 'm', text: '\\f + text' }],
    message: 'unclosed-note · JUD 3:7',
    tool: { name: 'scripture-kitchen', version: 'v0.1.24' }
  }
]

describe('the source text findings (origin: source)', () => {
  const list = parseFindings(SOURCE_FILE)

  it('reads the places, the count and the origin', () => {
    expect(list[0]).toMatchObject({ origin: 'source', count: 12, book: 'jud' })
    expect(list[0].samples).toEqual([
      { chapter: 1, verse: 5, verseLast: undefined },
      { chapter: 1, verse: 9, verseLast: undefined },
      { chapter: 2, verse: 3, verseLast: 4 }
    ])
    expect(isSourceText(list[0])).toBe(true)
    expect(isSourceText(parseFindings(FILE)[0])).toBe(false)
  })

  it("shows the capped severity, never the checker's own: an error of the source checker is a warning, not a red Problem", () => {
    expect(list[1].severity).toBe('warning') // `severity` is capped by the backend, `source_severity` is the checker's error
    // a record that arrives uncapped is capped here too
    const [raw] = parseFindings([{ code: 'unclosed-note', origin: 'source', severity: 'error' }])
    expect(raw.severity).toBe('warning')
    expect(displayedSeverity('error', 'source')).toBe('warning')
    expect(displayedSeverity('info', 'source')).toBe('info')
    // an error that is not about the source text (a repository that timed out) stays a problem
    expect(displayedSeverity('error', undefined)).toBe('error')
    expect(parseFindings(FILE)[3].severity).toBe('error')
  })

  it('puts a record with origin source in the source group, even for a code the table does not know', () => {
    const [f] = parseFindings([
      { code: 'a-new-checker-code', origin: 'source', severity: 'warning' }
    ])
    expect(groupOf(f)).toBe('source')
    expect(messageIds(f).known).toBe(false)
    expect(groupFindings(list).source).toHaveLength(2)
    expect(groupFindings(list).document).toHaveLength(0)
  })

  it('has a message and the source group for each of the 15 codes, and the Passages and STET codes in their own groups', () => {
    const source = [
      'unknown-marker',
      'designator-malformed',
      'verse-without-designator',
      'chapter-without-designator',
      'chapter-duplicate',
      'chapter-out-of-order',
      'chapter-gap',
      'verse-duplicate',
      'verse-out-of-order',
      'unclosed-note',
      'verse-number-glued',
      'verse-number-bare',
      'chapter-without-verse-markers',
      'html-in-text',
      'merge-conflict-marker'
    ]
    for (const code of source) expect(FINDING_MESSAGES[code]?.group, code).toBe('source')
    // the codes only the Passages and STET cores write (DOC's page never gets them): since the findings note became the kit's they are in the groups of those pages
    // (what you provided / the Bible text), and the two cross-chapter notes are hidden on purpose
    expect(FINDING_MESSAGES.chapter_not_found?.group).toBe('text')
    expect(FINDING_MESSAGES.range_verses_not_found?.group).toBe('text')
    expect(FINDING_MESSAGES.verse_reference_not_understood?.group).toBe('input')
    expect(FINDING_MESSAGES.cross_chapter_middle_included).toBeUndefined()
    expect(FINDING_MESSAGES.cross_chapter_middle_skipped).toBeUndefined()
  })

  it('writes the located items compactly: book, places, up to three', () => {
    expect(placesLine(list[0])).toBe('JUD 1:5 · 1:9 · 2:3-4')
    expect(placesLine(list[1])).toBe('JUD 3:7')
    expect(placeText({ chapter: 4 })).toBe('4')
    expect(placeText({ chapter: 4, verse: 2, verseLast: 2 })).toBe('4:2')
    expect(placesLine(parseFindings(FILE)[1])).toBe('') // no places in a record of the pipeline
    // more than three samples: three are kept
    const [many] = parseFindings([
      {
        code: 'verse-duplicate',
        origin: 'source',
        severity: 'warning',
        samples: [1, 2, 3, 4, 5].map((v) => ({ chapter: 1, verse: v }))
      }
    ])
    expect(many.samples).toHaveLength(3)
  })

  it("names a record's own chapter and verse when it has no samples, and ignores samples without a chapter", () => {
    const [a] = parseFindings([
      {
        code: 'unclosed-note',
        origin: 'source',
        severity: 'warning',
        book: 'mrk',
        chapter: 15,
        verse: 3
      }
    ])
    expect(placesLine(a)).toBe('MRK 15:3')
    const [b] = parseFindings([
      {
        code: 'unclosed-note',
        origin: 'source',
        severity: 'warning',
        samples: [{ verse: 3 }, 'x', null]
      }
    ])
    expect(placesLine(b)).toBe('')
  })

  it('leaves book and chapter to the places line: the subject line keeps language, resource and repository', () => {
    expect(subjectOf(list[0])).toEqual(['ceb', 'ulb', 'https://git.door43.org/x/ceb_ulb'])
  })
})

describe('the note: only for a warning or a problem', () => {
  it('is shown for a warning or a problem and not for an info-only document', () => {
    const list = parseFindings(FILE)
    expect(hasNote(list)).toBe(true)
    expect(hasNote(list.filter((f) => f.severity === 'warning'))).toBe(true)
    expect(hasNote(list.filter((f) => f.severity === 'error'))).toBe(true)
    expect(hasNote(list.filter((f) => f.severity === 'info'))).toBe(false)
    expect(hasNote([])).toBe(false)
    expect(hasNote(parseFindings(SOURCE_FILE))).toBe(true) // a source problem is a warning
  })
})

describe('the pointer sentence setting (DOC_SOURCE_FIX_HINT)', () => {
  it('is neutral unless the deployment says none', () => {
    expect(fixHintSetting(undefined)).toBe('neutral')
    expect(fixHintSetting('')).toBe('neutral')
    expect(fixHintSetting('neutral')).toBe('neutral')
    expect(fixHintSetting('NONE')).toBe('none')
    expect(fixHintSetting(' none ')).toBe('none')
    expect(fixHintSetting('something else')).toBe('neutral')
  })

  it('the neutral wording names no tool', () => {
    for (const id of ['common_findings_source_origin', 'common_findings_source_fix_hint'])
      expect(english[id], id).not.toMatch(
        /kitchen|onion|sefer|usfm|scripture-kitchen|doc-usfm|github|git\b/i
      )
    expect(english['common_findings_source_origin']).toBe(
      'This comes from the source resource, not from DOC. DOC printed the text as the resource has it.'
    )
    expect(english['common_findings_source_fix_hint']).toBe(
      'Source text problems like this are normally corrected in the source resource itself, by the team that maintains it. The details below say where to look.'
    )
  })

  it('the unclosed note is explained as the document prints it: the text after it is in the note, not in the verse', () => {
    expect(
      messageIds(
        parseFindings([{ code: 'unclosed-note', origin: 'source', severity: 'warning' }])[0]
      ).explain
    ).toBe('common_finding_src_note_explain')
    expect(english['common_finding_src_note_explain']).toBe(
      'A note starts but is not closed, so the text after it is printed in the note, not in the verse.'
    )
    expect(english['common_finding_src_note_explain']).not.toMatch(/\b(never|lost|may)\b/i)
  })

  it('the capital-case book name note is an info record about the source with its own plain words, and no user-facing message says "never"', () => {
    const [f] = parseFindings([
      {
        code: 'book_name_from_toc',
        severity: 'info',
        origin: 'source',
        lang: 'id',
        resource: 'ayt',
        book: 'gen',
        h: 'KEJADIAN',
        shown: 'Kejadian',
        marker: 'toc1',
        detail: 'text'
      }
    ])
    expect(f.severity).toBe('info')
    expect(groupOf(f)).toBe('source')
    expect(messageIds(f).known).toBe(true)
    expect(messageIds(f).title).toBe('common_finding_book_name_toc_title')
    for (const id of [
      'common_finding_book_name_toc_title',
      'common_finding_book_name_toc_explain'
    ]) {
      expect(english[id]).not.toMatch(/\bnever\b/i)
    }
  })
})
