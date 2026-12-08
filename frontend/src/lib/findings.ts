// The findings of a generated document: what DOC left out, repaired, substituted or thinks looks wrong, as the document's `<key>.findings.json` file says it (next to the
// document on the file server). This file is the page's side of them: how the file is read (and why a file that is missing or broken is no finding and no error), which
// code is about the requester's document and which about the source resources, how bad one is, and which web catalog messages say it in plain words in the page language
// (docs/L10N.md, "Findings"). Nothing here imports Svelte, a store or the environment, so a unit test can read all of it.
//
// The file is the platform's (the Rust stack writes it); DOC's own stack (Python) writes none, and the same page runs on both, so every way of not getting the file is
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
  /** The backend's own English text for this finding: book, chapter, verse, counts and samples; shown as written, in the technical detail. */
  text: string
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
  | 'doc_finding_no_verse_text_title'
  | 'doc_finding_no_verse_text_explain'
  | 'doc_finding_name_from_kitchen_title'
  | 'doc_finding_name_from_kitchen_explain'
  | 'doc_finding_name_english_title'
  | 'doc_finding_name_english_explain'
  | 'doc_finding_labels_fell_back_title'
  | 'doc_finding_labels_fell_back_explain'
  | 'doc_finding_labels_draft_title'
  | 'doc_finding_labels_draft_explain'
  | 'doc_finding_english_book_name_title'
  | 'doc_finding_english_book_name_explain'
  | 'doc_finding_verses_not_found_title'
  | 'doc_finding_verses_not_found_explain'
  | 'doc_finding_resource_missing_title'
  | 'doc_finding_resource_missing_explain'
  | 'doc_finding_source_repaired_title'
  | 'doc_finding_source_repaired_explain'
  | 'doc_finding_html_no_verses_title'
  | 'doc_finding_html_no_verses_explain'
  | 'doc_finding_pdf_engine_title'
  | 'doc_finding_pdf_engine_explain'
  | 'doc_finding_email_doubt_title'
  | 'doc_finding_email_doubt_explain'
  | 'doc_finding_email_not_sent_title'
  | 'doc_finding_email_not_sent_explain'
  | 'doc_finding_scripture_left_out_title'
  | 'doc_finding_scripture_left_out_explain'
  | 'doc_finding_verse_number_glued_title'
  | 'doc_finding_verse_number_glued_explain'
  | 'doc_finding_notes_unmatched_title'
  | 'doc_finding_notes_unmatched_explain'
  | 'doc_finding_link_plain_title'
  | 'doc_finding_link_plain_explain'
  | 'doc_finding_tw_no_space_title'
  | 'doc_finding_tw_no_space_explain'
  | 'doc_finding_tw_all_words_title'
  | 'doc_finding_tw_all_words_explain'
  | 'doc_finding_repo_unavailable_title'
  | 'doc_finding_repo_unavailable_explain'
  | 'doc_finding_repo_stale_title'
  | 'doc_finding_repo_stale_explain'
  | 'doc_finding_file_unreadable_title'
  | 'doc_finding_file_unreadable_explain'
  | 'doc_finding_catalog_row_title'
  | 'doc_finding_catalog_row_explain'
  | 'doc_finding_catalog_stale_title'
  | 'doc_finding_catalog_stale_explain'
  | 'doc_finding_manifest_title'
  | 'doc_finding_manifest_explain'
  | 'doc_finding_unknown_book_title'
  | 'doc_finding_unknown_book_explain'
  | 'doc_finding_name_looks_english_title'
  | 'doc_finding_name_looks_english_explain'
  | 'doc_finding_chapter_beyond_title'
  | 'doc_finding_chapter_beyond_explain'
  | 'doc_finding_source_defects_title'
  | 'doc_finding_source_defects_explain'
  | 'doc_finding_other_title'
  | 'doc_finding_other_explain'

export const FINDING_MESSAGES: Record<string, FindingMessage> = {
  // ── About your document: what the requester sees in the document or can act on ──
  no_verse_text_notice: M(
    'document',
    'doc_finding_no_verse_text_title',
    'doc_finding_no_verse_text_explain'
  ),
  name_from_kitchen: M(
    'document',
    'doc_finding_name_from_kitchen_title',
    'doc_finding_name_from_kitchen_explain'
  ),
  name_fell_back_to_english: M(
    'document',
    'doc_finding_name_english_title',
    'doc_finding_name_english_explain'
  ),
  labels_fell_back: M(
    'document',
    'doc_finding_labels_fell_back_title',
    'doc_finding_labels_fell_back_explain'
  ),
  labels_used_draft: M(
    'document',
    'doc_finding_labels_draft_title',
    'doc_finding_labels_draft_explain'
  ),
  english_book_name_in_source: M(
    'document',
    'doc_finding_english_book_name_title',
    'doc_finding_english_book_name_explain'
  ),
  usfm_not_found: M(
    'document',
    'doc_finding_verses_not_found_title',
    'doc_finding_verses_not_found_explain'
  ),
  resource_not_in_catalog: M(
    'document',
    'doc_finding_resource_missing_title',
    'doc_finding_resource_missing_explain'
  ),
  unresolved_request: M(
    'document',
    'doc_finding_resource_missing_title',
    'doc_finding_resource_missing_explain'
  ),
  requested_resource_absent: M(
    'document',
    'doc_finding_resource_missing_title',
    'doc_finding_resource_missing_explain'
  ),
  usfm_repaired: M(
    'document',
    'doc_finding_source_repaired_title',
    'doc_finding_source_repaired_explain'
  ),
  usfm_verse_inferred: M(
    'document',
    'doc_finding_source_repaired_title',
    'doc_finding_source_repaired_explain'
  ),
  html_no_verses: M(
    'document',
    'doc_finding_html_no_verses_title',
    'doc_finding_html_no_verses_explain'
  ),
  pdf_engine_fallback: M(
    'document',
    'doc_finding_pdf_engine_title',
    'doc_finding_pdf_engine_explain'
  ),
  email_in_doubt: M('document', 'doc_finding_email_doubt_title', 'doc_finding_email_doubt_explain'),
  email_not_sent: M(
    'document',
    'doc_finding_email_not_sent_title',
    'doc_finding_email_not_sent_explain'
  ),
  usfm_arity_unsupported: M(
    'document',
    'doc_finding_scripture_left_out_title',
    'doc_finding_scripture_left_out_explain'
  ),
  usfm_verse_number_glued: M(
    'document',
    'doc_finding_verse_number_glued_title',
    'doc_finding_verse_number_glued_explain'
  ),
  notes_never_matched: M(
    'document',
    'doc_finding_notes_unmatched_title',
    'doc_finding_notes_unmatched_explain'
  ),
  notes_chapter_without_scripture: M(
    'document',
    'doc_finding_notes_unmatched_title',
    'doc_finding_notes_unmatched_explain'
  ),
  xref_target_missing: M(
    'document',
    'doc_finding_link_plain_title',
    'doc_finding_link_plain_explain'
  ),
  xref_dead_in_output: M(
    'document',
    'doc_finding_link_plain_title',
    'doc_finding_link_plain_explain'
  ),
  tw_word_rule_no_space_script: M(
    'document',
    'doc_finding_tw_no_space_title',
    'doc_finding_tw_no_space_explain'
  ),
  tw_used_words_without_scripture: M(
    'document',
    'doc_finding_tw_all_words_title',
    'doc_finding_tw_all_words_explain'
  ),
  // ── About the source resources: for the maintainers and the content teams ──
  repo_unavailable: M(
    'source',
    'doc_finding_repo_unavailable_title',
    'doc_finding_repo_unavailable_explain'
  ),
  repo_served_stale: M('source', 'doc_finding_repo_stale_title', 'doc_finding_repo_stale_explain'),
  repo_unreadable: M(
    'source',
    'doc_finding_file_unreadable_title',
    'doc_finding_file_unreadable_explain'
  ),
  catalog_row_invalid: M(
    'source',
    'doc_finding_catalog_row_title',
    'doc_finding_catalog_row_explain'
  ),
  catalog_served_stale: M(
    'source',
    'doc_finding_catalog_stale_title',
    'doc_finding_catalog_stale_explain'
  ),
  manifest_unreadable: M('source', 'doc_finding_manifest_title', 'doc_finding_manifest_explain'),
  unknown_book_code: M(
    'source',
    'doc_finding_unknown_book_title',
    'doc_finding_unknown_book_explain'
  ),
  name_looks_english: M(
    'source',
    'doc_finding_name_looks_english_title',
    'doc_finding_name_looks_english_explain'
  ),
  book_name_looks_english: M(
    'source',
    'doc_finding_name_looks_english_title',
    'doc_finding_name_looks_english_explain'
  ),
  chapter_beyond_table: M(
    'source',
    'doc_finding_chapter_beyond_title',
    'doc_finding_chapter_beyond_explain'
  ),
  usfm_lint: M('source', 'doc_finding_source_defects_title', 'doc_finding_source_defects_explain'),
  usfm_chapter_number_malformed: M(
    'source',
    'doc_finding_source_defects_title',
    'doc_finding_source_defects_explain'
  ),
  usfm_book_id_missing: M(
    'source',
    'doc_finding_source_defects_title',
    'doc_finding_source_defects_explain'
  ),
  usfm_verses_ambiguous: M(
    'source',
    'doc_finding_source_defects_title',
    'doc_finding_source_defects_explain'
  ),
  // codes for the maintainers that have no message of their own (rare, and the English detail says all there is): the source group with the generic message
  owner_prefix_stripped: M('source', 'doc_finding_other_title', 'doc_finding_other_explain'),
  title_file_multiline: M('source', 'doc_finding_other_title', 'doc_finding_other_explain'),
  name_normalisation_would_change: M(
    'source',
    'doc_finding_other_title',
    'doc_finding_other_explain'
  ),
  usfm_chapter_empty: M('source', 'doc_finding_other_title', 'doc_finding_other_explain'),
  secondary_chapter_missing: M('source', 'doc_finding_other_title', 'doc_finding_other_explain')
}

/** The generic messages for a code the table above does not know. */
export const OTHER_MESSAGE = {
  title: 'doc_finding_other_title',
  explain: 'doc_finding_other_explain'
} as const

/** How the severities are ordered, worst first. */
const RANK: Record<Severity, number> = { error: 0, warning: 1, info: 2 }

function severityOf(value: unknown): Severity {
  // an unknown word is the quietest: the page never makes a problem out of something it cannot read
  return value === 'error' || value === 'warning' || value === 'info' ? value : 'info'
}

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
    out.push({
      code,
      severity: severityOf(raw.severity),
      lang: optionalString(raw.lang),
      book: optionalString(raw.book),
      chapter:
        typeof raw.chapter === 'number' && Number.isFinite(raw.chapter) ? raw.chapter : undefined,
      resource: optionalString(raw.resource),
      repo: optionalString(raw.repo),
      text: textOf(raw)
    })
  }
  return out
}

/**
 * Fetch and read a document's findings file. Every way of not getting it is an empty list, never an error: no file (the Python stack writes none: 404), a network error,
 * a body that is not JSON, JSON that is not a list. `fetchImpl` is the browser's `fetch` unless a test gives one.
 */
export async function fetchFindings(
  url: string,
  fetchImpl: typeof fetch = (...args) => fetch(...args)
): Promise<DocFinding[]> {
  try {
    const response = await fetchImpl(url, { cache: 'no-store' })
    if (!response.ok) return []
    return parseFindings(await response.json())
  } catch {
    return []
  }
}

/** The group of a finding: the table's, and for a code the table does not know, the requester's own document (it is the group that is open, so nothing unknown is hidden). */
export function groupOf(f: DocFinding): Group {
  return FINDING_MESSAGES[f.code]?.group ?? 'document'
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
): 'doc_findings_severity_error' | 'doc_findings_severity_warning' | 'doc_findings_severity_info' {
  return severity === 'error'
    ? 'doc_findings_severity_error'
    : severity === 'warning'
      ? 'doc_findings_severity_warning'
      : 'doc_findings_severity_info'
}

/** The small facts a technical reader scans for, as the machine fields give them (language code, book code, chapter, resource, repository), in that order. */
export function subjectOf(f: DocFinding): string[] {
  return [
    f.lang,
    f.book,
    f.chapter === undefined ? undefined : String(f.chapter),
    f.resource,
    f.repo
  ].filter((x): x is string => x !== undefined)
}
