/** A small HTTP client for the document API and the file server, the way DOC's tests use them (POST a request, poll /task_status, read the file). */

import { readFile } from "node:fs/promises"

export interface Endpoints {
  /** DOC's API, e.g. http://localhost:5005 */
  api: string
  /** DOC's file server, e.g. http://localhost:8089 */
  files: string
}

export interface TaskOutcome {
  key: string
}

export interface Reply {
  status: number
  text: string
  json: unknown
}

export const sleep = (ms: number): Promise<void> => new Promise((r) => setTimeout(r, ms))

export function endpointsFromEnv(env: NodeJS.ProcessEnv = process.env): Endpoints {
  const api = (env["E2E_BASE_URL"] ?? "http://localhost:5005").replace(/\/$/, "")
  const files = (env["E2E_FILES_URL"] ?? "http://localhost:8089").replace(/\/$/, "")
  return { api, files }
}

export class Api {
  readonly ep: Endpoints
  private readonly timeoutMs: number

  constructor(ep: Endpoints, timeoutMs = 600_000) {
    this.ep = ep
    this.timeoutMs = timeoutMs
  }

  async request(method: "GET" | "POST", path: string, body?: unknown): Promise<Reply> {
    const init: RequestInit = { method, signal: AbortSignal.timeout(120_000) }
    if (body !== undefined) {
      init.headers = { "content-type": "application/json" }
      init.body = JSON.stringify(body)
    }
    const res = await fetch(`${this.ep.api}${path}`, init)
    const text = await res.text()
    let json: unknown = null
    try {
      json = JSON.parse(text)
    } catch {
      json = null
    }
    return { status: res.status, text, json }
  }

  /** Poll /task_status/{id} until SUCCESS (the document key) or FAILURE (throws), the way tests/shared/utils.py check_result does, but without its 4 s sleep. */
  async waitForTask(taskId: string): Promise<TaskOutcome> {
    const deadline = Date.now() + this.timeoutMs
    let delay = 100
    for (;;) {
      const r = await this.request("GET", `/task_status/${encodeURIComponent(taskId)}`)
      const j = r.json as { state?: string; result?: string } | null
      if (j?.state === "SUCCESS" && typeof j.result === "string") {
        if (r.status !== 200) throw new Error(`task_status answered ${r.status} for a finished task`)
        return { key: j.result }
      }
      if (j?.state === "FAILURE") throw new Error(`Received FAILURE state for task ${taskId}: ${r.text.slice(0, 300)}`)
      if (Date.now() > deadline) throw new Error(`task ${taskId} did not finish within ${this.timeoutMs / 1000} s (last state ${j?.state ?? r.status})`)
      await sleep(delay)
      delay = Math.min(delay * 1.5, 1000)
    }
  }

  /** The finished file from the file server (or from E2E_OUTPUT_DIR when the stack under test has no file server, e.g. the local developer stack); null when it is not there. */
  async file(key: string, suffix: string): Promise<{ status: number; bytes: Uint8Array } | null> {
    const dir = process.env["E2E_OUTPUT_DIR"]
    if (dir) {
      try {
        return { status: 200, bytes: new Uint8Array(await readFile(`${dir}/${key}.${suffix}`)) }
      } catch {
        return null
      }
    }
    const res = await fetch(`${this.ep.files}/${encodeURIComponent(key)}.${suffix}`, { signal: AbortSignal.timeout(120_000) })
    if (res.status === 404) return null
    return { status: res.status, bytes: new Uint8Array(await res.arrayBuffer()) }
  }

  async post(path: string, body: unknown): Promise<Reply> {
    return this.request("POST", path, body)
  }

  /** POST a document request and wait for it: the key of the finished document. */
  async makeDocument(path: string, body: unknown): Promise<{ key: string; reply: Reply }> {
    const reply = await this.post(path, body)
    const taskId = (reply.json as { task_id?: unknown } | null)?.task_id
    if (reply.status !== 200 || (typeof taskId !== "string" && typeof taskId !== "number")) {
      throw new Error(`POST ${path} answered ${reply.status}: ${reply.text.slice(0, 300)}`)
    }
    const { key } = await this.waitForTask(String(taskId))
    return { key, reply }
  }
}
