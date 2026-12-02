// The Passages API, typed by the contract (../../../contract/passages-openapi.json, generated into schema.d.ts by `npm run gen:api`).
// Each function does what the hand-written fetch it replaces did (same URL, method, headers, body), and returns the status, the text and the parsed JSON.
import type { components } from './schema'

export type Schemas = components['schemas']
export type PassagesDocumentRequestBody = Schemas['PassagesDocumentRequestBody']
export type BibleReferenceBody = Schemas['BibleReferenceBody']

export type SurveyPath =
  | '/nt_survey_rg_passages'
  | '/ot_survey_rg1_passages'
  | '/ot_survey_rg2_passages'
  | '/ot_survey_rg3_passages'
  | '/ot_survey_rg4_passages'

export type ApiResult<T> = { ok: boolean; status: number; statusText: string; data: T }

async function send<T>(url: string, init?: RequestInit): Promise<ApiResult<T>> {
  const response = await fetch(url, init)
  const data = (await response.json()) as T
  return { ok: response.ok, status: response.status, statusText: response.statusText, data }
}

/** GET /{nt_survey_rg_passages | ot_survey_rgN_passages}/{lang_code} */
export function getSurvey(apiRootUrl: string, survey: SurveyPath, langCode: string) {
  const url = `${apiRootUrl}${survey}/${langCode}`
  console.log(`url: ${url}`)
  return send<BibleReferenceBody[]>(url)
}

/** GET /passages/stet_verse_list/{lang_code} */
export function getStetVerseList(apiRootUrl: string, langCode: string) {
  const url = `${apiRootUrl}/passages/stet_verse_list/${langCode}`
  console.log(`url: ${url}`)
  return send<BibleReferenceBody[]>(url)
}

/** GET /passages/task_status/{task_id} */
export function getTaskStatus(apiRootUrl: string, taskId: string) {
  return send<Schemas['TaskStatusBody']>(`${apiRootUrl}/passages/task_status/${taskId}`, { method: 'GET' })
}

/** POST /passages/document_docx (the body is the snake_case request of the contract) */
export function postDocumentRequest(apiRootUrl: string, body: PassagesDocumentRequestBody) {
  return send<Schemas['TaskCreated'] & { detail?: string }>(`${apiRootUrl}/passages/document_docx`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body)
  })
}
