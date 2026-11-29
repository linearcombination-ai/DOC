/** The shape of e2e/cases.json (written by tools/e2e/extract_cases.py from DOC's pytest files) and a runner for one case. */
import { Api, type Reply } from "./client.ts"
import { bodyOf, isWithinDistance, runHtmlCheck, type CheckKind } from "./checks.ts"

export type Step =
  | { op: "get"; path: string }
  | { op: "post"; path: string; json?: unknown }
  | { op: "assert_status"; status: number }
  | { op: "assert_json_truthy" }
  | { op: "check"; kind: CheckKind; suffix: string; poll_seconds: number; remember?: boolean }
  | { op: "within_distance"; phrase1: string; phrase2: string; distance: number }

export interface Case {
  module: string
  name: string
  id: string
  status: "run" | "skip"
  steps: Step[]
  note?: string
}

export interface CaseFile {
  source: string
  marker_expression: string
  module_skips: string[]
  cases: Case[]
}

export type Outcome = { status: "passed" } | { status: "failed"; message: string } | { status: "skipped"; message: string }

/** `$TO_EMAIL_ADDRESS` in the data stands for DOC's `settings.TO_EMAIL_ADDRESS` (its .env: fake@example.com). */
function fill(value: unknown, email: string): unknown {
  if (value === "$TO_EMAIL_ADDRESS") return email
  if (Array.isArray(value)) return value.map((v) => fill(v, email))
  if (value && typeof value === "object") return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, fill(v, email)]))
  return value
}

const truthy = (v: unknown): boolean => (Array.isArray(v) ? v.length > 0 : v && typeof v === "object" ? Object.keys(v).length > 0 : Boolean(v))

export async function runCase(api: Api, c: Case, email: string): Promise<Outcome> {
  if (c.status === "skip") return { status: "skipped", message: "skipped in DOC's tests (pytest.mark.skip)" }
  let response: Reply | null = null
  let key: string | null = null
  try {
    for (const step of c.steps) {
      if (step.op === "get" || step.op === "post") {
        response = await api.request(step.op === "get" ? "GET" : "POST", step.path, step.op === "post" ? fill(step.json, email) : undefined)
      } else if (step.op === "assert_status") {
        if (!response || response.status !== step.status)
          throw new Error(`expected status ${step.status}, got ${response?.status}: ${response?.text.slice(0, 200)}`)
      } else if (step.op === "assert_json_truthy") {
        if (!response || !truthy(response.json)) throw new Error("response.json() is empty")
      } else if (step.op === "check") {
        const taskId = (response?.json as { task_id?: unknown } | null)?.task_id
        if (!taskId) throw new Error(`no task_id in the response (${response?.status}): ${response?.text.slice(0, 300)}`)
        const done = await api.waitForTask(String(taskId))
        key = done.key
        const file = await api.file(key, step.suffix)
        if (!file || file.status !== 200) throw new Error(`finished document ${key}.${step.suffix} is not on the file server`)
        if (step.kind !== "result") {
          const html = await api.file(key, "html")
          if (!html) throw new Error(`HTML output file ${key}.html does not exist`)
          runHtmlCheck(step.kind, new TextDecoder().decode(html.bytes))
        }
      } else if (step.op === "within_distance") {
        if (!key) throw new Error("within_distance without a finished document")
        const html = await api.file(key, "html")
        const body = html ? bodyOf(new TextDecoder().decode(html.bytes)) : null
        if (body === null) throw new Error("Body not found in HTML")
        if (!isWithinDistance(body, step.phrase1, step.phrase2, step.distance)) {
          throw new Error(
            "Two phrases should be near each other, within the specified distance, otherwise book then lang algo is not being used when it should be",
          )
        }
      }
    }
    return { status: "passed" }
  } catch (e) {
    return { status: "failed", message: e instanceof Error ? e.message : String(e) }
  }
}
