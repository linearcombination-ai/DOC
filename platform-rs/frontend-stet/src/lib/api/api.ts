// The STET API, typed by the contract (../../../contract/stet-openapi.json, generated into schema.d.ts by `npm run gen:api`).
// Each function does what the hand-written fetch it replaces did (same URL, method, headers, body), and returns the status, the text and the parsed JSON.
import type { components } from './schema'

export type Schemas = components['schemas']
export type StetDocumentRequestBody = Schemas['StetDocumentRequestBody']
export type TaskStatusBody = Schemas['TaskStatusBody']
export type LanguageEntry = Schemas['LanguageEntry']

export type ApiResult<T> = { ok: boolean; status: number; statusText: string; data: T; requestId: string | null }

async function send<T>(url: string, init?: RequestInit): Promise<ApiResult<T>> {
  const response = await fetch(url, init)
  // a refusal that is not JSON (a proxy's page, Starlette's plain `Internal Server Error`) is still an answer: the status says what happened
  let data: T
  try {
    data = (await response.json()) as T
  } catch (e) {
    if (response.ok) throw e
    data = {} as T
  }
  return { ok: response.ok, status: response.status, statusText: response.statusText, data, requestId: response.headers.get('x-request-id') }
}

/** GET /stet/source_languages (the header says whether the page is on the production domain) */
export async function getSourceLanguages(url: string, isProduction: boolean) {
  const response = await fetch(url, { headers: { 'X-Is-Production': isProduction ? 'true' : 'false' } })
  if (!response.ok) {
    console.log(`Error: ${response.statusText}`)
    throw new Error(response.statusText)
  }
  return (await response.json()) as LanguageEntry[]
}

/**
 * GET /stet/languages_without_bible: the codes of the languages the catalog lists with no Bible text (a STET document cannot be made with one). Not in the contract
 * document (a plain `{"lang_codes": [...]}`, which the page reads once), so it is typed here.
 */
export async function getLanguagesWithoutBible(apiRootUrl: string): Promise<string[]> {
  const response = await fetch(`${apiRootUrl}/stet/languages_without_bible`)
  if (!response.ok) throw new Error(response.statusText)
  const body = (await response.json()) as { lang_codes?: unknown }
  return Array.isArray(body.lang_codes) ? body.lang_codes.filter((c): c is string => typeof c === 'string') : []
}

/** GET /stet/target_languages/{lang0_code} */
export async function getTargetLanguages(url: string) {
  const response = await fetch(url)
  if (!response.ok) {
    console.log(`Error: ${response.statusText}`)
    throw new Error(response.statusText)
  }
  return (await response.json()) as LanguageEntry[]
}

/** GET /stet/task_status/{task_id} */
export function getTaskStatus(apiRootUrl: string, taskId: string) {
  return send<TaskStatusBody>(`${apiRootUrl}/stet/task_status/${taskId}`, { method: 'GET' })
}

/** POST /stet/documents_docx */
export function postDocumentRequest(apiRootUrl: string, body: StetDocumentRequestBody) {
  return send<{ task_id: string; detail?: string }>(`${apiRootUrl}/stet/documents_docx`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body)
  })
}
