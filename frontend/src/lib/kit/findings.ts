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

/**
 * Who can act on a finding, and what it is about. Four headings exist: the requester's own document (labels, email, no Bible text for a language), what the person provided
 * (STET's Word file, Passages' choices), the Bible text the catalog has or lacks for the chosen language, books and verses, and the maintainers' source resources. DOC fills
 * `document` and `source` only (what it shows is unchanged); STET and Passages fill `input` and `text` as well.
 */
export type Group = 'document' | 'input' | 'text' | 'source'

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
  /** The places of a summary entry of STET and Passages (`Luke 3:16`, `table 1, row 7`): up to ten, with `count` for how many there were in all. `undefined` for any other record. */
  examples?: string[]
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
  | 'common_finding_chapter_not_found_title'
  | 'common_finding_chapter_not_found_explain'
  | 'common_finding_range_verses_title'
  | 'common_finding_range_verses_explain'
  | 'common_finding_verse_ref_title'
  | 'common_finding_verse_ref_explain'
  | 'common_finding_book_name_toc_title'
  | 'common_finding_book_name_toc_explain'
  | 'common_finding_row_empty_title'
  | 'common_finding_row_empty_explain'
  | 'common_finding_header_row_title'
  | 'common_finding_header_row_explain'
  | 'common_finding_ref_unparsed_title'
  | 'common_finding_ref_unparsed_explain'
  | 'common_finding_part_dropped_title'
  | 'common_finding_part_dropped_explain'
  | 'common_finding_book_name_unresolved_title'
  | 'common_finding_book_name_unresolved_explain'
  | 'common_finding_tail_kept_title'
  | 'common_finding_tail_kept_explain'
  | 'common_finding_markdown_title'
  | 'common_finding_markdown_explain'
  | 'common_finding_file_lost_title'
  | 'common_finding_file_lost_explain'
  | 'common_finding_file_table_title'
  | 'common_finding_file_table_explain'
  | 'common_finding_file_format_title'
  | 'common_finding_file_format_explain'
  | 'common_finding_unpaired_title'
  | 'common_finding_unpaired_explain'
  | 'common_finding_language_dropped_title'
  | 'common_finding_language_dropped_explain'
  | 'common_finding_second_unused_title'
  | 'common_finding_second_unused_explain'
  | 'common_finding_book_missing_title'
  | 'common_finding_book_missing_explain'
  | 'common_finding_verses_missing_title'
  | 'common_finding_verses_missing_explain'
  | 'common_finding_verse_bridge_title'
  | 'common_finding_verse_bridge_explain'
  | 'common_finding_target_name_title'
  | 'common_finding_target_name_explain'
  | 'common_finding_book_list_title'
  | 'common_finding_book_list_explain'
  | 'common_finding_version_chosen_title'
  | 'common_finding_version_chosen_explain'
  | 'common_finding_scheme_unsure_title'
  | 'common_finding_scheme_unsure_explain'
  | 'common_finding_schemes_differ_title'
  | 'common_finding_schemes_differ_explain'
  | 'common_finding_scheme_dissent_title'
  | 'common_finding_scheme_dissent_explain'
  | 'common_finding_verse_label_title'
  | 'common_finding_verse_label_explain'
  | 'common_finding_other_title'
  | 'common_finding_other_explain'

// the messages several codes share (they mean the same to the reader)
const FILE_LOST = M('input', 'common_finding_file_lost_title', 'common_finding_file_lost_explain')
const FILE_TABLE = M('input', 'common_finding_file_table_title', 'common_finding_file_table_explain')
const FILE_FORMAT = M('input', 'common_finding_file_format_title', 'common_finding_file_format_explain')
const BOOK_MISSING = M('text', 'common_finding_book_missing_title', 'common_finding_book_missing_explain')
const CHAPTER_MISSING = M('text', 'common_finding_chapter_not_found_title', 'common_finding_chapter_not_found_explain')
const VERSES_MISSING = M('text', 'common_finding_verses_missing_title', 'common_finding_verses_missing_explain')
const VERSE_BRIDGE = M('text', 'common_finding_verse_bridge_title', 'common_finding_verse_bridge_explain')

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
  // ── What the person provided, and the Bible text it was matched against (the STET and Passages handlers write these) ──
  // the STET input file: what could not be read or was skipped
  source_row_empty: M('input', 'common_finding_row_empty_title', 'common_finding_row_empty_explain'),
  source_header_row: M('input', 'common_finding_header_row_title', 'common_finding_header_row_explain'),
  reference_unparsed: M('input', 'common_finding_ref_unparsed_title', 'common_finding_ref_unparsed_explain'),
  verse_part_dropped: M('input', 'common_finding_part_dropped_title', 'common_finding_part_dropped_explain'),
  verse_reference_not_understood: M('input', 'common_finding_verse_ref_title', 'common_finding_verse_ref_explain'),
  book_name_unresolved: M('input', 'common_finding_book_name_unresolved_title', 'common_finding_book_name_unresolved_explain'),
  reference_tail_not_localized: M('input', 'common_finding_tail_kept_title', 'common_finding_tail_kept_explain'),
  definition_markdown_unsupported: M('input', 'common_finding_markdown_title', 'common_finding_markdown_explain'),
  // the Word file: content that was not read, the table that is not the expected shape, formatting that could not be read
  text_outside_runs: FILE_LOST,
  body_text_outside_table: FILE_LOST,
  body_element_not_read: FILE_LOST,
  nested_table_not_read: FILE_LOST,
  table_not_read: FILE_LOST,
  cell_content_control_not_read: FILE_LOST,
  content_control_not_read: FILE_LOST,
  merged_cell_unresolved: FILE_LOST,
  column4_marked_no_block: FILE_LOST,
  column4_unmatched_text: FILE_LOST,
  column4_mixed_shapes: FILE_LOST,
  no_table: FILE_TABLE,
  several_tables: FILE_TABLE,
  row_cell_count: FILE_TABLE,
  merged_cells: FILE_TABLE,
  no_body: FILE_TABLE,
  no_paragraphs: FILE_TABLE,
  no_styles_part: FILE_FORMAT,
  no_default_paragraph_style: FILE_FORMAT,
  style_flag_unreadable: FILE_FORMAT,
  unknown_break_type: FILE_FORMAT,
  // Passages: the passages the person chose
  passage_unpaired: M('input', 'common_finding_unpaired_title', 'common_finding_unpaired_explain'),
  reference_language_dropped: M('input', 'common_finding_language_dropped_title', 'common_finding_language_dropped_explain'),
  second_language_unused: M('input', 'common_finding_second_unused_title', 'common_finding_second_unused_explain'),
  // the Bible text: no text for the language (the same message as DOC's "no Bible text"; `visibleFindings` shows one of the two), books, chapters and verses that are not in it
  no_usfm_resource: M('document', 'common_finding_no_verse_text_title', 'common_finding_no_verse_text_explain'),
  book_list_empty: M('text', 'common_finding_book_list_title', 'common_finding_book_list_explain'),
  book_not_loaded: BOOK_MISSING,
  book_not_available: BOOK_MISSING,
  chapter_missing: CHAPTER_MISSING,
  chapter_not_found: CHAPTER_MISSING,
  verse_missing: VERSES_MISSING,
  verse_not_found: VERSES_MISSING,
  range_verses_not_found: M('text', 'common_finding_range_verses_title', 'common_finding_range_verses_explain'),
  verse_inside_bridge: VERSE_BRIDGE,
  bridged_verse_empty: VERSE_BRIDGE,
  target_book_name_missing: M('text', 'common_finding_target_name_title', 'common_finding_target_name_explain'),
  resource_type_chosen: M('text', 'common_finding_version_chosen_title', 'common_finding_version_chosen_explain'),
  // the numbering of a Bible's verses (versification), sniffed from the Bible: findings only, no verse is changed
  scheme_undetermined: M('text', 'common_finding_scheme_unsure_title', 'common_finding_scheme_unsure_explain'),
  schemes_differ: M('text', 'common_finding_schemes_differ_title', 'common_finding_schemes_differ_explain'),
  scheme_dissent: M('text', 'common_finding_scheme_dissent_title', 'common_finding_scheme_dissent_explain'),
  // the verse number STET and Passages print is the source's own label, so a label that is not a plain number (a letter, a list, a word joined to it) is flagged (info, places as examples)
  verse_label_not_plain: M('text', 'common_finding_verse_label_title', 'common_finding_verse_label_explain'),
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

/**
 * The codes the page deliberately does not show: they stay in the findings file for whoever reads it, but would only make noise on the page. A test reads every code the Rust
 * sources can write and fails if one is neither in `FINDING_MESSAGES` nor here, so a new code has to be decided. Why each is hidden:
 * `compat_flags` is in every STET and Passages file (showing it would give every document a note); `resource_type_order_dependent` is about a Python set; the cross-chapter
 * pair, `bridge_text_under_member` and `verse_from_bridge` are said by the note in the cell itself; `verse_text_empty` and `verse_without_text` by the cell's own quiet line;
 * `source_row_suspect`, `style_id_not_found`, `table_of_contents_not_read`, the two `definition_style_read_as_*` and `column4_shapes` are information about how the file was read,
 * with nothing for the person to do; `range_text_overwritten` is raised only in the Python-parity setting.
 */
export const HIDDEN_CODES: ReadonlySet<string> = new Set([
  'compat_flags',
  'resource_type_order_dependent',
  'cross_chapter_middle_included',
  'cross_chapter_middle_skipped',
  'bridge_text_under_member',
  'verse_from_bridge',
  'verse_text_empty',
  'verse_without_text',
  'source_row_suspect',
  'style_id_not_found',
  'table_of_contents_not_read',
  'definition_style_read_as_bullet',
  'definition_style_read_as_plain',
  'column4_shapes',
  'range_text_overwritten'
])

/**
 * What the page shows of a list: the hidden codes are left out, and the quiet "no Bible text for this language" note (info, `no_verse_text_notice`) is left out of a language
 * for which the file also has the warning that says the same (`no_usfm_resource`, which Passages writes), so the person reads it once.
 */
export function visibleFindings(list: DocFinding[]): DocFinding[] {
  const noBible = new Set(list.filter((f) => f.code === 'no_usfm_resource').map((f) => f.lang ?? ''))
  return list.filter(
    (f) =>
      !HIDDEN_CODES.has(f.code) && !(f.code === 'no_verse_text_notice' && noBible.has(f.lang ?? ''))
  )
}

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

/** How many places a summary entry names at most, and how long one may be. */
export const MAX_EXAMPLES = 10
const MAX_EXAMPLE_LENGTH = 200

/** The places of a summary entry (`examples`: a list of short texts); `undefined` when the record has none (it is not a summary). */
function examplesOf(v: unknown): string[] | undefined {
  if (!Array.isArray(v)) return undefined
  return v
    .filter((e): e is string => typeof e === 'string' && e.trim() !== '')
    .map((e) => (e.length > MAX_EXAMPLE_LENGTH ? `${e.slice(0, MAX_EXAMPLE_LENGTH)}…` : e))
    .slice(0, MAX_EXAMPLES)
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
      examples: examplesOf(raw.examples),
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

/** The places of a summary entry, `Luke 3:16 · Luke 3:18`, or `''` for a record that is not a summary or names none. */
export function examplesLine(f: DocFinding): string {
  return (f.examples ?? []).join(' · ')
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
  input: DocFinding[]
  text: DocFinding[]
  source: DocFinding[]
}

/** The findings split by who can act and what they are about, each group worst first. */
export function groupFindings(list: DocFinding[]): Grouped {
  const sorted = bySeverity(list)
  return {
    document: sorted.filter((f) => groupOf(f) === 'document'),
    input: sorted.filter((f) => groupOf(f) === 'input'),
    text: sorted.filter((f) => groupOf(f) === 'text'),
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
