// The progress text of a document job. The API sends the state as an English phrase ("Locating assets"); the page compares it with these phrases to move the
// progress bar and shows the phrase in the reader's language. A phrase this table does not know is shown as it came.
import type { Translate } from './messages'

export const TASK_STATE_IDS = {
  'Receiving request': 'common_task_receiving_request',
  'Locating assets': 'common_task_locating_assets',
  'Provisioning asset files': 'common_task_provisioning_asset_files',
  'Parsing asset files': 'common_task_parsing_asset_files',
  'Assembling content': 'common_task_assembling_content',
  'Provisioning USFM asset files for TW resource': 'common_task_provisioning_usfm_tw',
  'Parsing USFM asset files for TW resource': 'common_task_parsing_usfm_tw',
  'Limiting TW words': 'common_task_limiting_tw_words',
  'Converting to PDF': 'common_task_converting_pdf',
  'Converting to ePub': 'common_task_converting_epub',
  'Converting to Docx': 'common_task_converting_docx',
  'Sending email': 'common_task_sending_email'
} as const

export type TaskStateId = (typeof TASK_STATE_IDS)[keyof typeof TASK_STATE_IDS]

/** The state of a job as the page shows it. */
export function taskStateText(state: string, t: Translate<TaskStateId>): string {
  const id = (TASK_STATE_IDS as Record<string, TaskStateId>)[state]
  return id ? t(id) : state
}
