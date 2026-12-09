// What a failure says to the person, in words (docs/L10N.md, "Plain errors"). A document can fail in three places: the job (the API answers `FAILURE` with
// `{code, message, retryable}`), the request (the API refuses it with an HTTP status, and for 503 a `code`) and the network (nothing answers). Each ends here as the
// id of a catalog message; a code with no message of its own gets the plain generic one. Pure functions: no Svelte, no browser, no network.
//
// The ids are written out as quoted strings so the catalog test that finds the ids the pages use sees every one of them.
import type { Values } from './l10n/messages'

/** A failure, as the page learned it. */
export type Failure = {
  kind: 'job' | 'request' | 'network'
  /** The job's failure code (`no_usfm_resource`) or, for a refused request, the `code` the refusal carries. */
  code?: string
  /** The HTTP status of a refused request. */
  status?: number
  /** The job's own English message: read only to find the language a `no_usfm_resource` failure names. It is not shown. */
  message?: string
  /** The request id the API gave the request (`X-Request-Id`), shown small so the person can report it. */
  reference?: string
}

/** The names the page knows the languages by, to say which language a message is about. */
export type FailureContext = {
  /** The source language: `[code, name]`, or nothing for a page with one language list. */
  source?: [string, string]
  target?: [string, string]
}

export type FailureText = { id: string; values: Record<string, string> }

const GENERIC = 'common_error_generic'
const REFERENCE = 'common_error_reference'

/** The failure codes a job can end with that have a message of their own, and the id of that message. */
export const JOB_FAILURE_IDS: Record<string, string> = {
  // the request itself
  invalid_request: 'common_failure_invalid_request',
  // the language has no Bible text (STET), or its source file cannot be used
  no_usfm_resource: 'stet_no_bible',
  stet_source_missing: 'stet_failure_source_file',
  stet_source_unreadable: 'stet_failure_source_file',
  // the texts cannot be fetched now
  catalog_unavailable: 'common_failure_unavailable',
  repo_unavailable: 'common_failure_unavailable',
  // a text was fetched but cannot be used
  usfm_unreadable: 'common_failure_resource_unreadable',
  resource_unreadable: 'common_failure_resource_unreadable',
  unknown_resource_type: 'common_failure_resource_unreadable',
  resource_unavailable: 'common_failure_no_content',
  // it took too long
  stage_timeout: 'common_failure_timeout',
  job_ceiling: 'common_failure_timeout',
  core_timeout: 'common_failure_timeout',
  // the service is full
  disk_space_low: 'common_failure_busy',
  queue_unavailable: 'common_failure_busy',
  // the email
  email_retry: 'common_failure_email',
  // a problem on our side that may pass
  output_io: 'common_failure_server',
  scratch_io: 'common_failure_server',
  template_io: 'common_failure_server',
  internal_panic: 'common_failure_server',
  internal_cancelled: 'common_failure_server',
  core_spawn: 'common_failure_server',
  core_wait: 'common_failure_server',
  core_crashed: 'common_failure_server',
  core_failed: 'common_failure_server',
  core_protocol: 'common_failure_server',
  core_cancelled: 'common_failure_server',
  docx_render_failed: 'common_failure_server',
  docx_worker_cancelled: 'common_failure_server',
  docx_output_missing: 'common_failure_server',
  docx_output_invalid: 'common_failure_server'
}

/** The HTTP statuses of a refused request that have a message of their own. */
export const STATUS_FAILURE_IDS: Record<number, string> = {
  413: 'common_failure_too_large',
  422: 'common_failure_invalid_request',
  429: 'common_failure_busy',
  500: 'common_failure_server',
  502: 'common_failure_network',
  503: 'common_failure_busy',
  504: 'common_failure_network'
}

/** The failure of a job that ended `FAILURE`, from the answer of `GET .../task_status/{id}` (`result` is `{code, message, retryable}` there; an older server sends none). */
export function jobFailure(result: unknown, reference?: string): Failure {
  const r = typeof result === 'object' && result !== null ? (result as Record<string, unknown>) : {}
  return {
    kind: 'job',
    code: typeof r.code === 'string' ? r.code : undefined,
    message: typeof r.message === 'string' ? r.message : undefined,
    reference
  }
}

/** The failure of a request the API refused. `data` is the parsed body, if it had one (a 422 has a list in `detail`, a 503 a `code`). */
export function requestFailure(status: number, data: unknown, reference?: string | null): Failure {
  const d = typeof data === 'object' && data !== null ? (data as Record<string, unknown>) : {}
  return { kind: 'request', status, code: typeof d.code === 'string' ? d.code : undefined, reference: reference ?? undefined }
}

/** The failure of a request that got no answer (the connection was lost, or the server is not there). */
export function networkFailure(): Failure {
  return { kind: 'network' }
}

/** The language a `no_usfm_resource` message names: `pmy has no USFM resource type ...`. */
export function languageOfNoBible(message: string | undefined): string | undefined {
  return message?.match(/^(\S+) has no USFM resource type/)?.[1]
}

function nameOf(code: string | undefined, context: FailureContext): string {
  for (const l of [context.source, context.target]) if (l && l[0] === code) return l[1]
  return code ?? ''
}

/** The message that says what went wrong: its id and the values it needs. */
export function failureText(failure: Failure, context: FailureContext = {}): FailureText {
  if (failure.kind === 'network') return { id: 'common_failure_network', values: {} }
  if (failure.kind === 'request') {
    const byCode = failure.code ? JOB_FAILURE_IDS[failure.code] : undefined
    return { id: byCode ?? (failure.status !== undefined ? STATUS_FAILURE_IDS[failure.status] : undefined) ?? GENERIC, values: {} }
  }
  const id = (failure.code ? JOB_FAILURE_IDS[failure.code] : undefined) ?? GENERIC
  if (id === 'stet_no_bible') {
    const code = languageOfNoBible(failure.message)
    // the message names the language lacking the text; if it did not, the target is the one a person is most likely to have chosen without one
    return { id, values: { language: code ? nameOf(code, context) : context.target?.[1] ?? '' } }
  }
  if (id === 'stet_failure_source_file') return { id, values: { language: context.source?.[1] ?? failure.message?.match(/stet_([\w-]+)\.docx/)?.[1] ?? '' } }
  return { id, values: {} }
}

/** The words for a failure, and the small reference line (empty when the request has no id). */
export function failureWords(failure: Failure, t: (id: never, values?: Values) => string, context: FailureContext = {}): { text: string; reference: string } {
  const { id, values } = failureText(failure, context)
  return { text: t(id as never, values), reference: failure.reference ? t(REFERENCE as never, { reference: failure.reference }) : '' }
}
