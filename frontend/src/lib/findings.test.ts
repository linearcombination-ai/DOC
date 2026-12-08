// The findings of a generated document: the file's shape, the grouping by who can act, the severity order, the plain-language message of each code, and the silent
// degradation (the Python stack writes no findings file: a missing file, a failed request and a broken body all mean "nothing to show", never an error).
import { describe, expect, it, vi } from 'vitest'
import doc from '$catalog/doc/en.json'
import {
  FINDING_MESSAGES,
  OTHER_MESSAGE,
  bySeverity,
  fetchFindings,
  groupFindings,
  groupOf,
  messageIds,
  parseFindings,
  subjectOf,
  worstSeverity,
  type DocFinding
} from './findings'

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

  it('yields nothing for what is not the file: not a list, entries that are not objects or have no code', () => {
    for (const bad of [null, undefined, 3, 'text', {}, { code: 'x' }, true])
      expect(parseFindings(bad)).toEqual([])
    expect(parseFindings([])).toEqual([])
    expect(
      parseFindings([null, 7, 'x', [], {}, { severity: 'error' }, { code: '' }, { code: 12 }])
    ).toEqual([])
    // a good entry among bad ones is kept
    expect(
      parseFindings([null, { code: 'usfm_repaired', severity: 'info' }, 5]).map((f) => f.code)
    ).toEqual(['usfm_repaired'])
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

  it('every finding message of the English catalog is used by a code (or is the generic one)', () => {
    const used = new Set<string>([OTHER_MESSAGE.title, OTHER_MESSAGE.explain])
    for (const m of Object.values(FINDING_MESSAGES)) {
      used.add(m.title)
      used.add(m.explain)
    }
    const finding = Object.keys(english).filter((id) => id.startsWith('doc_finding_'))
    expect(finding.filter((id) => !used.has(id))).toEqual([])
  })

  it('the codes the pipeline writes into a findings file each have a message', () => {
    // the document-level codes of doc-jobs (pipeline.rs, labeler.rs) and of the core (doc-model FindingCode) that a requester or a maintainer can act on
    const pipeline = [
      'no_verse_text_notice',
      'name_from_kitchen',
      'labels_fell_back',
      'labels_used_draft',
      'english_book_name_in_source',
      'usfm_not_found',
      'usfm_repaired',
      'resource_not_in_catalog',
      'html_no_verses',
      'pdf_engine_fallback',
      'email_in_doubt',
      'email_not_sent'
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
      'name_from_kitchen',
      'name_fell_back_to_english',
      'name_looks_english',
      'manifest_unreadable'
    ]
    for (const code of contract) expect(FINDING_MESSAGES[code], code).toBeDefined()
  })

  it("splits as the design says: the requester's things in the document group, the maintainers' in the source group", () => {
    const doc = [
      'no_verse_text_notice',
      'name_from_kitchen',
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
