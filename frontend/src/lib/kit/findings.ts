// The findings of a generated document: what DOC left out, repaired, substituted or thinks looks wrong, as the document's findings say it. DOC reads the file
// `<key>.findings.json` next to the document on the file server; STET and Passages read the summary of the same file from their API (`GET /stet/findings/<key>`,
// `GET /passages/findings/<key>`: one entry per code and language with a count and a few examples, never a line per verse). One implementation for the three apps (the
// captain's rule: what the apps share is written once, in the kit): this file is the pure side (how the list is read, which code is about what the person gave and
// which about the Bible text or the source resources, how bad one is, which web catalog messages say it in plain words in the page language, docs/L10N.md "Findings").
// Nothing here imports Svelte, a store, the environment or `fetch`, so a unit test can read all of it; `findingsLoad.ts` fetches.
//
// The file is the platform's (the Rust stack writes it); DOC's own stack (Python) writes none, and the same pages run on both, so every way of not getting the file is
// "no findings": there is nothing to show and nothing to complain about.

export type Severity = 'error' | 'warning' | 'info'

/** Who can act on a finding: the requester (their document, their request) or the maintainers and content teams (the source resources). */
export type Group = 'document' | 'source'

/** One entry of the file, as far as the page cares: the machine fields, and the English text the backend wrote (`message`, or `detail` in the entries of the core). */
export interface DocFinding {
  code: string
  severity: Severity
  lang?: string
  book?: string
  chapter?: number
  resource?: string
  repo?: string
  verse?: number
  verseLast?: number
  /** `source` when the record is about the text of a source resource (a defect in what the team that maintains the resource wrote), not about DOC or the request. */
  origin?: string
  /** How many times the defect occurs in this book (source records), and up to three places where. */
  count?: number
  samples: Place[]
  /** The backend's own English text for this finding: book, chapter, verse, counts and samples; shown as written, in the technical detail. */
  text: string
}

/** One place in a book: a chapter, with a verse (or a verse range) when the record has one. */
export interface Place {
  chapter: number
  verse?: number
  verseLast?: number
}

/** What the page shows for one finding: its group and the catalog messages of its title and its one-line explanation. */
export interface FindingMessage {
  group: Group
  title: FindingId
  explain: FindingId
}

/**
 * The web catalog messages of the codes the pipeline writes into a document's findings file (and of the resource-level codes of `doc-contract`, which a later page will
 * show). The ids are written out here, not built from the code, so that the catalog test that finds the ids the pages use sees them. A code that has no entry here (a new
 * one, an unusual one) is shown with the backend's own text under a generic title: see `describeFinding`.
 *
 * Several codes may share one message when they mean the same to the reader (the two cross-reference codes, the three notes that are missing a verse).
 */
const M = (group: Group, title: FindingId, explain: FindingId): FindingMessage => ({
  group,
  title,
  explain
})

type FindingId =
  | 'common_finding_no_verse_text_title'
  | 'common_finding_no_verse_text_explain'
  | 'common_finding_name_english_title'
  | 'common_finding_name_english_explain'
  | 'common_finding_labels_fell_back_title'
  | 'common_finding_labels_fell_back_explain'
  | 'common_finding_labels_draft_title'
  | 'common_finding_labels_draft_explain'
  | 'common_finding_english_book_name_title'
  | 'common_finding_english_book_name_explain'
  | 'common_finding_verses_not_found_title'
  | 'common_finding_verses_not_found_explain'
  | 'common_finding_resource_missing_title'
  | 'common_finding_resource_missing_explain'
  | 'common_finding_source_repaired_title'
  | 'common_finding_source_repaired_explain'
  | 'common_finding_html_no_verses_title'
  | 'common_finding_html_no_verses_explain'
  | 'common_finding_pdf_engine_title'
  | 'common_finding_pdf_engine_explain'
  | 'common_finding_email_doubt_title'
  | 'common_finding_email_doubt_explain'
  | 'common_finding_email_not_sent_title'
  | 'common_finding_email_not_sent_explain'
  | 'common_finding_scripture_left_out_title'
  | 'common_finding_scripture_left_out_explain'
  | 'common_finding_verse_number_glued_title'
  | 'common_finding_verse_number_glued_explain'
  | 'common_finding_notes_unmatched_title'
  | 'common_finding_notes_unmatched_explain'
  | 'common_finding_link_plain_title'
  | 'common_finding_link_plain_explain'
  | 'common_finding_tw_no_space_title'
  | 'common_finding_tw_no_space_explain'
  | 'common_finding_tw_all_words_title'
  | 'common_finding_tw_all_words_explain'
  | 'common_finding_repo_unavailable_title'
  | 'common_finding_repo_unavailable_explain'
  | 'common_finding_repo_stale_title'
  | 'common_finding_repo_stale_explain'
  | 'common_finding_file_unreadable_title'
  | 'common_finding_file_unreadable_explain'
  | 'common_finding_catalog_row_title'
  | 'common_finding_catalog_row_explain'
  | 'common_finding_catalog_stale_title'
  | 'common_finding_catalog_stale_explain'
  | 'common_finding_manifest_title'
  | 'common_finding_manifest_explain'
  | 'common_finding_unknown_book_title'
  | 'common_finding_unknown_book_explain'
  | 'common_finding_name_looks_english_title'
  | 'common_finding_name_looks_english_explain'
  | 'common_finding_chapter_beyond_title'
  | 'common_finding_chapter_beyond_explain'
  | 'common_finding_source_defects_title'
  | 'common_finding_source_defects_explain'
  | 'common_finding_src_marker_title'
  | 'common_finding_src_marker_explain'
  | 'common_finding_src_number_title'
  | 'common_finding_src_number_explain'
  | 'common_finding_src_chapters_title'
  | 'common_finding_src_chapters_explain'
  | 'common_finding_src_verses_title'
  | 'common_finding_src_verses_explain'
  | 'common_finding_src_note_title'
  | 'common_finding_src_note_explain'
  | 'common_finding_src_glued_title'
  | 'common_finding_src_glued_explain'
  | 'common_finding_src_bare_title'
  | 'common_finding_src_bare_explain'
  | 'common_finding_src_no_verses_title'
  | 'common_finding_src_no_verses_explain'
  | 'common_finding_src_html_title'
  | 'common_finding_src_html_explain'
  | 'common_finding_src_merge_title'
  | 'common_finding_src_merge_explain'
  | 'common_finding_chapters_between_title'
  | 'common_finding_chapters_between_explain'
  | 'common_finding_chapters_between_skipped_title'
  | 'common_finding_chapters_between_skipped_explain'
  | 'common_finding_chapter_not_found_title'
  | 'common_finding_chapter_not_found_explain'
  | 'common_finding_range_verses_title'
  | 'common_finding_range_verses_explain'
  | 'common_finding_verse_ref_title'
  | 'common_finding_verse_ref_explain'
  | 'common_finding_book_name_toc_title'
  | 'common_finding_book_name_toc_explain'
  | 'common_finding_other_title'
  | 'common_finding_other_explain'

export const FINDING_MESSAGES: Record<string, FindingMessage> = {
  // ── About your document: what the requester sees in the document or can act on ──
  no_verse_text_notice: M(
    'document',
    'common_finding_no_verse_text_title',
    'common_finding_no_verse_text_explain'
  ),
  name_fell_back_to_english: M(
    'document',
    'common_finding_name_english_title',
    'common_finding_name_english_explain'
  ),
  labels_fell_back: M(
    'document',
    'common_finding_labels_fell_back_title',
    'common_finding_labels_fell_back_explain'
  ),
  labels_used_draft: M(
    'document',
    'common_finding_labels_draft_title',
    'common_finding_labels_draft_explain'
  ),
  english_book_name_in_source: M(
    'document',
    'common_finding_english_book_name_title',
    'common_finding_english_book_name_explain'
  ),
  usfm_not_found: M(
    'document',
    'common_finding_verses_not_found_title',
    'common_finding_verses_not_found_explain'
  ),
  resource_not_in_catalog: M(
    'document',
    'common_finding_resource_missing_title',
    'common_finding_resource_missing_explain'
  ),
  unresolved_request: M(
    'document',
    'common_finding_resource_missing_title',
    'common_finding_resource_missing_explain'
  ),
  requested_resource_absent: M(
    'document',
    'common_finding_resource_missing_title',
    'common_finding_resource_missing_explain'
  ),
  usfm_verse_inferred: M(
    'document',
    'common_finding_source_repaired_title',
    'common_finding_source_repaired_explain'
  ),
  html_no_verses: M(
    'document',
    'common_finding_html_no_verses_title',
    'common_finding_html_no_verses_explain'
  ),
  pdf_engine_fallback: M(
    'document',
    'common_finding_pdf_engine_title',
    'common_finding_pdf_engine_explain'
  ),
  email_in_doubt: M('document', 'common_finding_email_doubt_title', 'common_finding_email_doubt_explain'),
  email_not_sent: M(
    'document',
    'common_finding_email_not_sent_title',
    'common_finding_email_not_sent_explain'
  ),
  usfm_arity_unsupported: M(
    'document',
    'common_finding_scripture_left_out_title',
    'common_finding_scripture_left_out_explain'
  ),
  usfm_verse_number_glued: M(
    'document',
    'common_finding_verse_number_glued_title',
    'common_finding_verse_number_glued_explain'
  ),
  notes_never_matched: M(
    'document',
    'common_finding_notes_unmatched_title',
    'common_finding_notes_unmatched_explain'
  ),
  notes_chapter_without_scripture: M(
    'document',
    'common_finding_notes_unmatched_title',
    'common_finding_notes_unmatched_explain'
  ),
  xref_target_missing: M(
    'document',
    'common_finding_link_plain_title',
    'common_finding_link_plain_explain'
  ),
  xref_dead_in_output: M(
    'document',
    'common_finding_link_plain_title',
    'common_finding_link_plain_explain'
  ),
  tw_word_rule_no_space_script: M(
    'document',
    'common_finding_tw_no_space_title',
    'common_finding_tw_no_space_explain'
  ),
  tw_used_words_without_scripture: M(
    'document',
    'common_finding_tw_all_words_title',
    'common_finding_tw_all_words_explain'
  ),
  // ── About the source resources: for the maintainers and the content teams ──
  repo_unavailable: M(
    'source',
    'common_finding_repo_unavailable_title',
    'common_finding_repo_unavailable_explain'
  ),
  repo_served_stale: M('source', 'common_finding_repo_stale_title', 'common_finding_repo_stale_explain'),
  repo_unreadable: M(
    'source',
    'common_finding_file_unreadable_title',
    'common_finding_file_unreadable_explain'
  ),
  catalog_row_invalid: M(
    'source',
    'common_finding_catalog_row_title',
    'common_finding_catalog_row_explain'
  ),
  catalog_served_stale: M(
    'source',
    'common_finding_catalog_stale_title',
    'common_finding_catalog_stale_explain'
  ),
  manifest_unreadable: M('source', 'common_finding_manifest_title', 'common_finding_manifest_explain'),
  unknown_book_code: M(
    'source',
    'common_finding_unknown_book_title',
    'common_finding_unknown_book_explain'
  ),
  name_looks_english: M(
    'source',
    'common_finding_name_looks_english_title',
    'common_finding_name_looks_english_explain'
  ),
  book_name_looks_english: M(
    'source',
    'common_finding_name_looks_english_title',
    'common_finding_name_looks_english_explain'
  ),
  chapter_beyond_table: M(
    'source',
    'common_finding_chapter_beyond_title',
    'common_finding_chapter_beyond_explain'
  ),
  usfm_lint: M('source', 'common_finding_source_defects_title', 'common_finding_source_defects_explain'),
  usfm_chapter_number_malformed: M(
    'source',
    'common_finding_source_defects_title',
    'common_finding_source_defects_explain'
  ),
  usfm_book_id_missing: M(
    'source',
    'common_finding_source_defects_title',
    'common_finding_source_defects_explain'
  ),
  usfm_verses_ambiguous: M(
    'source',
    'common_finding_source_defects_title',
    'common_finding_source_defects_explain'
  ),
  // ── The defects of the source text (`origin: source`): the 10 codes of the source text checker and the 5 of DOC's own detectors; DOC prints the text as the source has it ──
  'unknown-marker': M('source', 'common_finding_src_marker_title', 'common_finding_src_marker_explain'),
  'designator-malformed': M(
    'source',
    'common_finding_src_number_title',
    'common_finding_src_number_explain'
  ),
  'verse-without-designator': M(
    'source',
    'common_finding_src_number_title',
    'common_finding_src_number_explain'
  ),
  'chapter-without-designator': M(
    'source',
    'common_finding_src_number_title',
    'common_finding_src_number_explain'
  ),
  'chapter-duplicate': M(
    'source',
    'common_finding_src_chapters_title',
    'common_finding_src_chapters_explain'
  ),
  'chapter-out-of-order': M(
    'source',
    'common_finding_src_chapters_title',
    'common_finding_src_chapters_explain'
  ),
  'chapter-gap': M('source', 'common_finding_src_chapters_title', 'common_finding_src_chapters_explain'),
  'verse-duplicate': M('source', 'common_finding_src_verses_title', 'common_finding_src_verses_explain'),
  'verse-out-of-order': M(
    'source',
    'common_finding_src_verses_title',
    'common_finding_src_verses_explain'
  ),
  'unclosed-note': M('source', 'common_finding_src_note_title', 'common_finding_src_note_explain'),
  'verse-number-glued': M('source', 'common_finding_src_glued_title', 'common_finding_src_glued_explain'),
  'verse-number-bare': M('source', 'common_finding_src_bare_title', 'common_finding_src_bare_explain'),
  'chapter-without-verse-markers': M(
    'source',
    'common_finding_src_no_verses_title',
    'common_finding_src_no_verses_explain'
  ),
  'html-in-text': M('source', 'common_finding_src_html_title', 'common_finding_src_html_explain'),
  'merge-conflict-marker': M(
    'source',
    'common_finding_src_merge_title',
    'common_finding_src_merge_explain'
  ),
  // ── Conditions of DOC's own (the Passages and STET pages write them) ──
  cross_chapter_middle_included: M(
    'document',
    'common_finding_chapters_between_title',
    'common_finding_chapters_between_explain'
  ),
  cross_chapter_middle_skipped: M(
    'document',
    'common_finding_chapters_between_skipped_title',
    'common_finding_chapters_between_skipped_explain'
  ),
  chapter_not_found: M(
    'document',
    'common_finding_chapter_not_found_title',
    'common_finding_chapter_not_found_explain'
  ),
  range_verses_not_found: M(
    'document',
    'common_finding_range_verses_title',
    'common_finding_range_verses_explain'
  ),
  verse_reference_not_understood: M(
    'document',
    'common_finding_verse_ref_title',
    'common_finding_verse_ref_explain'
  ),
  // codes for the maintainers that have no message of their own (rare, and the English detail says all there is): the source group with the generic message
  owner_prefix_stripped: M('source', 'common_finding_other_title', 'common_finding_other_explain'),
  title_file_multiline: M('source', 'common_finding_other_title', 'common_finding_other_explain'),
  name_normalisation_would_change: M(
    'source',
    'common_finding_other_title',
    'common_finding_other_explain'
  ),
  // the source's `\h` is all capitals and `\toc1`/`\toc2` has the same word in capital case: that spelling is the book's name (info; DOC changes no letter)
  book_name_from_toc: M('source', 'common_finding_book_name_toc_title', 'common_finding_book_name_toc_explain'),
  usfm_chapter_empty: M('source', 'common_finding_other_title', 'common_finding_other_explain'),
  secondary_chapter_missing: M('source', 'common_finding_other_title', 'common_finding_other_explain')
}

/** The generic messages for a code the table above does not know. */
export const OTHER_MESSAGE = {
  title: 'common_finding_other_title',
  explain: 'common_finding_other_explain'
} as const

/** How the severities are ordered, worst first. */
const RANK: Record<Severity, number> = { error: 0, warning: 1, info: 2 }

function severityOf(value: unknown): Severity {
  // an unknown word is the quietest: the page never makes a problem out of something it cannot read
  return value === 'error' || value === 'warning' || value === 'info' ? value : 'info'
}

/**
 * The severity the page shows. A defect of the source text is never DOC's failure, so a record about the source (`origin: source`) is shown at most as a warning, whatever
 * its own severity says: the backend already writes the capped word in `severity` (and the checker's own in `source_severity`), and this keeps the rule if a record ever
 * arrives with the uncapped one. Nothing about the source text is ever a red "Problem".
 */
export const SOURCE_SEVERITY_CEILING: Severity = 'warning'
export function displayedSeverity(severity: Severity, origin: string | undefined): Severity {
  return origin === 'source' && RANK[severity] < RANK[SOURCE_SEVERITY_CEILING]
    ? SOURCE_SEVERITY_CEILING
    : severity
}

function positiveInt(v: unknown): number | undefined {
  return typeof v === 'number' && Number.isInteger(v) && v > 0 ? v : undefined
}

/** The up to three places a record names (`samples`: chapter, verse, verse_last); an entry without a chapter is skipped. */
function placesOfRaw(v: unknown): Place[] {
  if (!Array.isArray(v)) return []
  const out: Place[] = []
  for (const e of v) {
    if (out.length >= MAX_PLACES) break
    if (e === null || typeof e !== 'object' || Array.isArray(e)) continue
    const r = e as Record<string, unknown>
    const chapter = positiveInt(r.chapter)
    if (chapter === undefined) continue
    out.push({ chapter, verse: positiveInt(r.verse), verseLast: positiveInt(r.verse_last) })
  }
  return out
}

/** How many places the page names for one finding. */
export const MAX_PLACES = 3

function textOf(raw: Record<string, unknown>): string {
  for (const key of ['detail', 'message']) {
    const v = raw[key]
    if (typeof v === 'string' && v.trim() !== '') return v
  }
  return ''
}

function optionalString(v: unknown): string | undefined {
  return typeof v === 'string' && v !== '' ? v : undefined
}

/**
 * The findings of a parsed file. Anything that is not the file's shape (not a list, an entry that is not an object or has no code) yields nothing for that part: the page
 * never throws on a file it does not understand, and an empty list is "nothing to show".
 */
export function parseFindings(data: unknown): DocFinding[] {
  if (!Array.isArray(data)) return []
  const out: DocFinding[] = []
  for (const entry of data) {
    if (entry === null || typeof entry !== 'object' || Array.isArray(entry)) continue
    const raw = entry as Record<string, unknown>
    const code = optionalString(raw.code)
    if (code === undefined) continue
    const origin = optionalString(raw.origin)
    const verse = positiveInt(raw.verse)
    const chapter =
      typeof raw.chapter === 'number' && Number.isFinite(raw.chapter) ? raw.chapter : undefined
    let samples = placesOfRaw(raw.samples)
    // a record with no samples but a place of its own (chapter, verse) names that one place
    if (samples.length === 0 && origin === 'source' && positiveInt(chapter) !== undefined) {
      samples = [{ chapter: chapter as number, verse, verseLast: positiveInt(raw.verse_last) }]
    }
    out.push({
      code,
      severity: displayedSeverity(severityOf(raw.severity), origin),
      origin,
      verse,
      verseLast: positiveInt(raw.verse_last),
      count: positiveInt(raw.count),
      samples,
      lang: optionalString(raw.lang),
      book: optionalString(raw.book),
      chapter,
      resource: optionalString(raw.resource),
      repo: optionalString(raw.repo),
      text: textOf(raw)
    })
  }
  return out
}

/**
 * The group of a finding. A record whose `origin` is `source` is about the source resource, whatever its code (a code a later checker adds is still a source problem); then the
 * table's group; and for a code the table does not know, the requester's own document (it is the group that is open, so nothing unknown is hidden).
 */
export function groupOf(f: DocFinding): Group {
  if (f.origin === 'source') return 'source'
  return FINDING_MESSAGES[f.code]?.group ?? 'document'
}

/** True when the finding is a defect of the source text (the general sentence "this comes from the source resource, not from DOC" is about these). */
export function isSourceText(f: DocFinding): boolean {
  return f.origin === 'source'
}

/**
 * Whether the page shows the note ("N notes about this document") under the download link: only when some finding is a warning or a problem. A document with info findings
 * only has no note; its findings are still in the details, behind a quiet "Details about this document".
 */
export function hasNote(list: DocFinding[]): boolean {
  return list.some((f) => f.severity === 'error' || f.severity === 'warning')
}

/** The pointer sentence under a source problem, by the deployment setting `DOC_SOURCE_FIX_HINT` (`none` or `neutral`); anything else, or no value, is `neutral`. */
export type FixHint = 'none' | 'neutral'
export function fixHintSetting(value: string | undefined): FixHint {
  return value?.trim().toLowerCase() === 'none' ? 'none' : 'neutral'
}

/** A place as text: `1:5`, `1:5-7`, `3`. */
export function placeText(p: Place): string {
  if (p.verse === undefined) return String(p.chapter)
  return p.verseLast !== undefined && p.verseLast > p.verse
    ? `${p.chapter}:${p.verse}-${p.verseLast}`
    : `${p.chapter}:${p.verse}`
}

/** The compact places line of a finding, `JUD 1:5 · 1:9 · 2:3`, or `''` when the record names no place. The count is the record's own (`count`), shown by the page next to it. */
export function placesLine(f: DocFinding): string {
  if ((f.samples ?? []).length === 0) return ''
  const places = f.samples.map(placeText).join(' · ')
  return f.book ? `${f.book.toUpperCase()} ${places}` : places
}

/** The message ids for a finding: its own, or the generic ones for a code the table does not know. */
export function messageIds(f: DocFinding): {
  title: FindingId
  explain: FindingId
  known: boolean
} {
  const m = FINDING_MESSAGES[f.code]
  // `known`: the code has a message of its own (not the generic one)
  return m && m.title !== OTHER_MESSAGE.title
    ? { title: m.title, explain: m.explain, known: true }
    : { ...OTHER_MESSAGE, known: false }
}

/** Errors first, then warnings, then info; the order the file gave inside one severity. */
export function bySeverity(list: DocFinding[]): DocFinding[] {
  return list
    .map((f, i) => ({ f, i }))
    .sort((a, b) => RANK[a.f.severity] - RANK[b.f.severity] || a.i - b.i)
    .map((x) => x.f)
}

export interface Grouped {
  document: DocFinding[]
  source: DocFinding[]
}

/** The findings split by who can act, each group worst first. */
export function groupFindings(list: DocFinding[]): Grouped {
  const sorted = bySeverity(list)
  return {
    document: sorted.filter((f) => groupOf(f) === 'document'),
    source: sorted.filter((f) => groupOf(f) === 'source')
  }
}

/** The worst severity present, which decides how loud the note is; `null` when there is no finding (and so no note). */
export function worstSeverity(list: DocFinding[]): Severity | null {
  let worst: Severity | null = null
  for (const f of list) if (worst === null || RANK[f.severity] < RANK[worst]) worst = f.severity
  return worst
}

/** The web catalog message that names a severity (a word, so the colour is never the only signal). */
export function severityMessageId(
  severity: Severity
): 'common_findings_severity_error' | 'common_findings_severity_warning' | 'common_findings_severity_info' {
  return severity === 'error'
    ? 'common_findings_severity_error'
    : severity === 'warning'
      ? 'common_findings_severity_warning'
      : 'common_findings_severity_info'
}

/** The small facts a technical reader scans for, as the machine fields give them (language code, book code, chapter, resource, repository), in that order. */
export function subjectOf(f: DocFinding): string[] {
  // the places line names book, chapter and verse of a located finding: the subject line then keeps language, resource and repository
  const located = (f.samples ?? []).length > 0
  return [
    f.lang,
    located ? undefined : f.book,
    located || f.chapter === undefined ? undefined : String(f.chapter),
    f.resource,
    f.repo
  ].filter((x): x is string => x !== undefined)
}
