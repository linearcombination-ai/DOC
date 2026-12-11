// The findings note for STET and Passages (frontend-kit/src/findings.ts, shared with DOC): every finding code the Rust sources of the two apps can write is either shown (it has a
// group and plain words) or deliberately hidden; the words are plain and in the English catalog; a summary entry from the API is read and shown with its count and places; the
// hidden codes and the doubled "no Bible text" note are left out. DOC's own tests of the same module are `frontend/src/lib/findings.test.ts`. Run by `npm run test:unit` in
// frontend-stet and frontend-passages (their vitest includes the kit).
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import common from '$catalog/common/en.json'
import {
  FINDING_MESSAGES,
  HIDDEN_CODES,
  MAX_EXAMPLES,
  bySeverity,
  examplesLine,
  groupFindings,
  groupOf,
  hasNote,
  messageIds,
  parseFindings,
  visibleFindings,
  type Group
} from './findings'
import { createFindingsLoader, fetchFindings } from './findingsLoad'

const english = common as Record<string, string>
const CRATES = resolve(dirname(fileURLToPath(import.meta.url)), '../../crates')

/** Every `.rs` file below a crate's `src` (not its `tests`, which hold fixtures with made-up codes). */
function sources(crate: string): string[] {
  const out: string[] = []
  const walk = (dir: string) => {
    for (const name of readdirSync(dir)) {
      const path = join(dir, name)
      if (statSync(path).isDirectory()) walk(path)
      else if (name.endsWith('.rs')) out.push(readFileSync(path, 'utf8'))
    }
  }
  walk(join(CRATES, crate, 'src'))
  return out
}

/** The string literal that follows `marker` (whitespace allowed between them), for each occurrence. */
function literalsAfter(src: string, marker: RegExp): string[] {
  return [...src.matchAll(marker)].map((m) => m[1])
}

/**
 * The codes the two apps can write into their findings files, read from the Rust sources: the cores (`Finding::new("code", ...)` and the `("code", Severity::..)` and `=> ("code", format!(..))`
 * pairs a variable code is chosen from), the Word reader the STET core uses, and the two handlers (`"code": "..."`, `info_finding("...")`). The codes of the source text defects
 * and of the shared resource lists are DOC's and have their own test (`doc-l10n/tests/web.rs`).
 */
function appCodes(): Set<string> {
  const codes = new Set<string>()
  for (const crate of ['doc-stet', 'doc-passages', 'doc-wordread']) {
    for (const src of sources(crate)) {
      for (const c of literalsAfter(src, /Finding::new\(\s*"([a-z_0-9]+)"/g)) codes.add(c)
      for (const c of literalsAfter(src, /\(\s*"([a-z_0-9]+)",\s*Severity::/g)) codes.add(c)
      for (const c of literalsAfter(src, /=>\s*\(\s*"([a-z_0-9]+)",\s*format!/g)) codes.add(c)
    }
  }
  for (const crate of ['doc-stet-handler', 'doc-passages-handler']) {
    for (const src of sources(crate)) {
      for (const c of literalsAfter(src, /"code":\s*"([a-z_0-9]+)"/g)) codes.add(c)
      for (const c of literalsAfter(src, /info_finding\(\s*"([a-z_0-9]+)"/g)) codes.add(c)
    }
  }
  return codes
}

describe('every code the STET and Passages sources write', () => {
  const found = appCodes()

  it('is found (the scan reads the sources)', () => {
    expect(found.size).toBeGreaterThan(50)
    for (const c of ['verse_missing', 'verse_not_found', 'source_row_empty', 'source_header_row', 'compat_flags', 'no_usfm_resource', 'merged_cells', 'email_in_doubt']) {
      expect(found.has(c), c).toBe(true)
    }
  })

  it('is either shown (a group and words) or deliberately hidden, and not both', () => {
    const undecided = [...found].filter((c) => !(c in FINDING_MESSAGES) && !HIDDEN_CODES.has(c))
    expect(undecided, 'a finding code of the Rust sources that is neither in FINDING_MESSAGES nor in HIDDEN_CODES (frontend-kit/src/findings.ts): decide where it belongs').toEqual([])
    const both = [...HIDDEN_CODES].filter((c) => c in FINDING_MESSAGES)
    expect(both, 'both shown and hidden').toEqual([])
  })
})

describe('the groups', () => {
  const group = (code: string): Group => groupOf({ code, severity: 'warning', samples: [], text: '' })

  it('put what the person provided, the Bible text and the source resources in their own groups', () => {
    for (const c of ['source_row_empty', 'source_header_row', 'reference_unparsed', 'verse_part_dropped', 'book_name_unresolved', 'reference_tail_not_localized', 'several_tables', 'text_outside_runs', 'passage_unpaired', 'reference_language_dropped', 'second_language_unused']) {
      expect(group(c), c).toBe('input')
    }
    for (const c of ['book_not_loaded', 'book_not_available', 'chapter_missing', 'chapter_not_found', 'verse_missing', 'verse_not_found', 'verse_inside_bridge', 'bridged_verse_empty', 'range_verses_not_found', 'target_book_name_missing', 'book_list_empty', 'resource_type_chosen']) {
      expect(group(c), c).toBe('text')
    }
    for (const c of ['no_usfm_resource', 'no_verse_text_notice', 'labels_fell_back', 'labels_used_draft', 'email_in_doubt', 'email_not_sent', 'usfm_not_found', 'resource_not_in_catalog']) {
      expect(group(c), c).toBe('document')
    }
    for (const c of ['verse-number-glued', 'verse-duplicate', 'repo_unavailable', 'repo_unreadable']) expect(group(c), c).toBe('source')
  })

  it('keep DOC\'s two groups as they were: no DOC code moved into the new groups', () => {
    for (const c of ['no_verse_text_notice', 'name_fell_back_to_english', 'usfm_not_found', 'resource_not_in_catalog', 'email_in_doubt', 'html_no_verses', 'xref_dead_in_output']) expect(group(c), c).toBe('document')
    for (const c of ['repo_unavailable', 'catalog_row_invalid', 'unknown-marker', 'usfm_lint', 'book_name_from_toc']) expect(group(c), c).toBe('source')
  })

  it('treat a record of the source text as a source finding whatever its code', () => {
    expect(groupOf({ code: 'verse_missing', severity: 'warning', origin: 'source', samples: [], text: '' })).toBe('source')
  })
})

describe('the words', () => {
  it('every shown code has a title and an explanation in the catalog: plain, one line, no code name, no "never"', () => {
    for (const [code, m] of Object.entries(FINDING_MESSAGES)) {
      for (const id of [m.title, m.explain]) {
        expect(english[id], `${code}: ${id}`).toBeTypeOf('string')
        expect(english[id], `${code}: ${id} is one line`).not.toMatch(/\n/)
        expect(english[id], `${code}: ${id} is plain`).not.toMatch(/\bnever\b|\b[a-z]+_[a-z_]+\b|python|Python|USFM|kitchen/)
      }
      expect(english[m.title], `${code} title is short`).not.toMatch(/\.$/)
    }
    for (const id of ['common_findings_group_input', 'common_findings_group_text', 'common_findings_in_document']) expect(english[id], id).toBeTypeOf('string')
  })

  it('has no message that no code uses (the new ones are all reached from the table)', () => {
    const used = new Set(Object.values(FINDING_MESSAGES).flatMap((m) => [m.title, m.explain]))
    const own = Object.keys(english).filter((i) => i.startsWith('common_finding_') && !i.startsWith('common_findings_'))
    expect(own.filter((i) => !used.has(i as never))).toEqual([])
  })

  it('says of the glued verse number that the source is written without a space and blames nobody', () => {
    const ids = messageIds({ code: 'verse-number-glued', severity: 'warning', samples: [], text: '' })
    expect(english[ids.explain]).toMatch(/no space/)
    expect(english[ids.explain]).not.toMatch(/\byou\b|\byour\b|mistake|wrong|error/i)
  })
})

describe('what the page shows of a file', () => {
  const entry = (code: string, severity = 'warning', extra: Record<string, unknown> = {}) => ({ code, severity, message: `${code} text`, ...extra })

  it('leaves out the codes that are hidden on purpose, so a file with only those has nothing to show', () => {
    const list = parseFindings([...HIDDEN_CODES].map((c) => entry(c, 'warning', { lang: 'gu' })))
    expect(list.length).toBe(HIDDEN_CODES.size)
    expect(visibleFindings(list)).toEqual([])
  })

  it('says "no Bible text for a language" once: the warning that says it hides the quiet note of the same language only', () => {
    const list = parseFindings([entry('no_verse_text_notice', 'info', { lang: 'pmy', cells: 12 }), entry('no_usfm_resource', 'warning', { lang: 'pmy' }), entry('no_verse_text_notice', 'info', { lang: 'gu' })])
    expect(visibleFindings(list).map((f) => `${f.code}:${f.lang}`)).toEqual(['no_usfm_resource:pmy', 'no_verse_text_notice:gu'])
    // DOC's file has no `no_usfm_resource`: its notice stays
    expect(visibleFindings(parseFindings([entry('no_verse_text_notice', 'info', { lang: 'pmy' })]))).toHaveLength(1)
  })

  it('reads the places and the count of a summary entry and bounds them', () => {
    const many = Array.from({ length: 30 }, (_, i) => `Luke 3:${i + 1}`)
    const [f] = parseFindings([entry('verse_missing', 'warning', { lang: 'gu', count: 40, examples: [...many, '', 7, '  '] })])
    expect(f.count).toBe(40)
    expect(f.examples).toHaveLength(MAX_EXAMPLES)
    expect(examplesLine(f)).toBe(many.slice(0, MAX_EXAMPLES).join(' · '))
    expect(parseFindings([entry('verse_missing')])[0].examples).toBeUndefined()
    expect(examplesLine(parseFindings([entry('verse_missing')])[0])).toBe('')
    expect(parseFindings([entry('x_y', 'info', { examples: 'not a list' })])[0].examples).toBeUndefined()
  })

  it('groups a STET summary: input problems, missing text and the source group, worst first, and a note only for a warning', () => {
    const list = visibleFindings(
      parseFindings([
        entry('source_row_empty', 'info', { count: 2, examples: ['table 1, row 18'] }),
        entry('verse_missing', 'warning', { lang: 'gu', count: 12, examples: ['John 3:99'] }),
        entry('source_header_row', 'warning', { examples: ['table 1, row 1'], count: 1 }),
        entry('verse-number-glued', 'warning', { origin: 'source', count: 2, samples: [{ chapter: 1, verse: 2 }], book: 'jud' }),
        entry('compat_flags', 'info')
      ])
    )
    const g = groupFindings(list)
    expect(g.input.map((f) => f.code)).toEqual(['source_header_row', 'source_row_empty'])
    expect(g.text.map((f) => f.code)).toEqual(['verse_missing'])
    expect(g.source.map((f) => f.code)).toEqual(['verse-number-glued'])
    expect(g.document).toEqual([])
    expect(hasNote(list)).toBe(true)
    expect(hasNote(visibleFindings(parseFindings([entry('source_row_empty', 'info'), entry('compat_flags', 'info')])))).toBe(false)
    expect(bySeverity(list)[0].severity).toBe('warning')
  })

  it('shows an unknown code in the document group under the generic words, so nothing unknown is hidden', () => {
    const [f] = parseFindings([entry('a_new_code')])
    expect(groupOf(f)).toBe('document')
    expect(messageIds(f).known).toBe(false)
    expect(visibleFindings([f])).toHaveLength(1)
  })
})

describe('the loader', () => {
  const answer = (body: unknown, ok = true) => (async () => ({ ok, json: async () => body }) as Response) as unknown as typeof fetch

  it('gives the list the address answers, and an empty list for every way of not getting it', async () => {
    expect(await fetchFindings('/x', answer([{ code: 'verse_missing', severity: 'warning', message: 'm' }]))).toHaveLength(1)
    expect(await fetchFindings('/x', answer([], false))).toEqual([])
    expect(await fetchFindings('/x', answer({ not: 'a list' }))).toEqual([])
    expect(await fetchFindings('/x', (async () => { throw new Error('offline') }) as unknown as typeof fetch)).toEqual([])
  })

  it('lets the answer of the later address win over a slower answer of the earlier one', async () => {
    const loader = createFindingsLoader()
    let release: (v: Response) => void = () => {}
    const slow = (() => new Promise<Response>((r) => (release = r))) as unknown as typeof fetch
    const first = loader.load('/first', slow)
    await loader.load('/second', answer([{ code: 'verse_missing', severity: 'warning', message: 'second' }]))
    release({ ok: true, json: async () => [{ code: 'book_not_available', severity: 'warning', message: 'first' }] } as Response)
    await first
    let seen: string[] = []
    loader.findings.subscribe((l) => (seen = l.map((f) => f.code)))()
    expect(seen).toEqual(['verse_missing'])
    await loader.load('', answer([]))
    loader.findings.subscribe((l) => (seen = l.map((f) => f.code)))()
    expect(seen).toEqual([])
  })
})
