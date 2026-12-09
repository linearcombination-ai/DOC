// The plain failure messages (frontend-kit/src/failures.ts): every failure code a job, a request or the network can end with says what went wrong in words, in the
// catalog's English (the real files), and a code with no message of its own falls to the plain generic one. Run by `npm run test:unit` in frontend-stet.
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { failureText, failureWords, jobFailure, JOB_FAILURE_IDS, languageOfNoBible, networkFailure, requestFailure, STATUS_FAILURE_IDS } from './failures'
import { translator } from './l10n/messages'
import common from '$catalog/common/en.json'
import stet from '$catalog/stet/en.json'

const english = { ...common, ...stet } as Record<string, string>
const t = translator(english, null, 'en')

/** The failure the worker wrote for the captain's request: source vi, target pmy (the log's code, message and retryable). */
const PMY = { code: 'no_usfm_resource', message: 'pmy has no USFM resource type for these books; DOC fails this document with a KeyError', retryable: false }

describe('a job that failed', () => {
  it('says in words that the language has no Bible text, naming the language, for the failure the captain met (vi to pmy)', () => {
    const { text, reference } = failureWords(jobFailure(PMY, 'req-1'), t, { source: ['vi', 'Tiếng Việt'], target: ['pmy', 'Papuan Malay'] })
    expect(text).toBe('Papuan Malay has no Bible text in our catalog, so a STET document cannot be made with it. Please choose another language.')
    expect(reference).toBe('Reference for support: req-1')
    expect(text).not.toMatch(/Uh Oh|USFM|KeyError/)
  })

  it('names the language the message names, whichever of the two it is', () => {
    expect(languageOfNoBible(PMY.message)).toBe('pmy')
    const asSource = { ...PMY, message: 'vi has no USFM resource type for these books; DOC fails this document with a KeyError' }
    expect(failureText(jobFailure(asSource), { source: ['vi', 'Tiếng Việt'], target: ['pmy', 'Papuan Malay'] }).values).toEqual({ language: 'Tiếng Việt' })
  })

  it('falls to the plain generic message, with no reference line when the request has no id, for a code with no message of its own', () => {
    const { text, reference } = failureWords(jobFailure({ code: 'job_serialize', message: 'x', retryable: false }), t)
    expect(text).toBe('Something went wrong. Please try again. If it keeps happening, contact us.')
    expect(reference).toBe('')
    expect(failureWords(jobFailure(undefined), t).text).toBe(text)
    expect(failureWords(jobFailure('not an object'), t).text).toBe(text)
  })

  it('says the source file cannot be used, naming the source language', () => {
    const f = jobFailure({ code: 'stet_source_missing', message: '/data/stet_vi.docx: not found', retryable: false })
    expect(failureWords(f, t, { source: ['vi', 'Tiếng Việt'] }).text).toBe('The STET source file for Tiếng Việt could not be used, so a document cannot be made from it. Please choose another source language, or contact us.')
  })
})

describe('a request that was refused, and the network', () => {
  const words = (f: ReturnType<typeof requestFailure>) => failureWords(f, t).text
  it('has a message for the statuses the API answers with', () => {
    expect(words(requestFailure(422, { detail: [{ msg: 'x' }] }))).toBe(english.common_failure_invalid_request)
    expect(words(requestFailure(413, {}))).toBe(english.common_failure_too_large)
    expect(words(requestFailure(503, { detail: 'The job queue is unavailable', code: 'queue_unavailable', retryable: true }, 'abc'))).toBe(english.common_failure_busy)
    expect(words(requestFailure(503, { detail: 'The server is short of disk space', code: 'disk_space_low', retryable: true }))).toBe(english.common_failure_busy)
    expect(words(requestFailure(500, undefined))).toBe(english.common_failure_server)
    expect(words(requestFailure(504, null))).toBe(english.common_failure_network)
    expect(failureWords(requestFailure(503, {}, 'abc'), t).reference).toBe('Reference for support: abc')
  })
  it('is the generic message for a status with none, and the network message for a lost connection', () => {
    expect(words(requestFailure(418, {}))).toBe(english.common_error_generic)
    expect(failureWords(networkFailure(), t).text).toBe('We could not reach the service. Please check your internet connection and try again.')
  })
})

describe('the table', () => {
  it('names only ids the catalog has, and every message of it is plain (no code names, no "never")', () => {
    for (const id of [...Object.values(JOB_FAILURE_IDS), ...Object.values(STATUS_FAILURE_IDS), 'common_error_generic', 'common_error_title', 'common_error_reference']) {
      expect(english[id], id).toBeTypeOf('string')
    }
    for (const id of Object.keys(english).filter((i) => i.startsWith('common_failure_') || i.startsWith('stet_failure_') || i === 'stet_no_bible' || i === 'common_error_generic' || i === 'common_error_title')) {
      expect(english[id], id).not.toMatch(/Uh Oh|\bnever\b|USFM|\bAPI\b|exception|\bcode\b|\b[A-Z]{2,}_[A-Z_]+\b/)
    }
  })

  /** The codes the Rust sources can end a job with (`JobError::permanent("code", ...)` and `transient`), found in the crates. */
  const sourceCodes = (): Set<string> => {
    const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../crates')
    const codes = new Set<string>()
    const walk = (dir: string) => {
      for (const name of readdirSync(dir)) {
        const path = join(dir, name)
        if (statSync(path).isDirectory()) {
          if (name !== 'tests' && name !== 'target') walk(path)
        } else if (name.endsWith('.rs')) {
          for (const m of readFileSync(path, 'utf8').matchAll(/(?:permanent|transient)\(\s*"([a-z_]+)"/g)) codes.add(m[1])
        }
      }
    }
    for (const crate of ['doc-jobs', 'doc-stet-handler', 'doc-passages-handler']) walk(join(root, crate, 'src'))
    return codes
  }

  /** The codes with no message of their own: the generic one is what they say. Each is a problem in our own pipeline the person cannot act on (or a path these two pages do not take: PDF). */
  const GENERIC = new Set([
    'docx_input_rejected', 'docx_render', 'core_input', 'core_encode', 'core_output', 'core_rejected', 'job_serialize', 'findings_encode',
    'parts_encode', 'kind_not_served', 'pdf_not_configured', 'pdf_unavailable', 'pdf_output_missing', 'pdf_output_invalid', 'pdf_engine_spawn', 'pdf_engine_wait',
    'pdf_engine_timeout', 'pdf_engine_cancelled', 'pdf_engine_failed', 'pdf_engine_crashed'
  ])

  it('covers every failure code of the Rust sources or lists it as one that falls to the generic message', () => {
    const found = sourceCodes()
    expect(found.size).toBeGreaterThan(40)
    const unplaced = [...found].filter((c) => !(c in JOB_FAILURE_IDS) && !GENERIC.has(c))
    expect(unplaced, 'a failure code with neither a message nor a place in GENERIC').toEqual([])
    for (const c of Object.keys(JOB_FAILURE_IDS)) {
      // queue_unavailable is the API's own code (a 503 answer), the rest are the job's
      if (c !== 'queue_unavailable') expect(found.has(c), `${c} is no longer a code of the Rust sources`).toBe(true)
    }
    for (const c of GENERIC) expect(c in JOB_FAILURE_IDS, c).toBe(false)
  })
})
