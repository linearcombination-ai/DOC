/** JUnit XML in the shape pytest writes (xunit2), so the pass table script compares the native suite with DOC's pytest run test by test. */
import type { Outcome } from "./cases.ts"

export interface Row {
  classname: string
  name: string
  seconds: number
  outcome: Outcome
}

const esc = (s: string): string =>
  s.replace(/[<>&"]/g, (c) => ({ "<": "&lt;", ">": "&gt;", "&": "&amp;", '"': "&quot;" })[c] ?? c).replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f]/g, "?")

export function junit(rows: Row[], suite = "native-e2e"): string {
  const failed = rows.filter((r) => r.outcome.status === "failed").length
  const skipped = rows.filter((r) => r.outcome.status === "skipped").length
  const cases = rows
    .map((r) => {
      const head = `<testcase classname="${esc(r.classname)}" name="${esc(r.name)}" time="${r.seconds.toFixed(3)}"`
      if (r.outcome.status === "passed") return `${head}/>`
      const tag = r.outcome.status === "failed" ? "failure" : "skipped"
      return `${head}><${tag} message="${esc(r.outcome.message.slice(0, 500))}"/></testcase>`
    })
    .join("\n")
  return `<?xml version="1.0" encoding="utf-8"?>\n<testsuites><testsuite name="${suite}" errors="0" failures="${failed}" skipped="${skipped}" tests="${rows.length}">\n${cases}\n</testsuite></testsuites>\n`
}
