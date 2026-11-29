/**
 * DOC's own end-to-end tests (tests/e2e/doc), as a native TypeScript suite.
 *
 *   node e2e/run-doc-cases.ts [--filter <regex>] [--shard <i>/<n>] [--concurrency <n>] [--junit <file>] [--cases <file>] [--list]
 *
 * Environment: E2E_BASE_URL (the API, default http://localhost:5005), E2E_FILES_URL (the file server, default http://localhost:8089),
 * E2E_CONCURRENCY (default 8), E2E_CASE_TIMEOUT_S (default 600), TO_EMAIL_ADDRESS (default fake@example.com, DOC's .env value).
 *
 * The cases are data (e2e/cases.json), generated from DOC's pytest files by tools/e2e/extract_cases.py with DOC's own test ids, markers and skips;
 * the Python tests stay in the repository as the parity oracle. Requests run in parallel against one stack (it shares its repository clones and
 * its document cache across them), and a task is polled every 0.1 to 1 s instead of every 4 s. Exit code 1 when any case fails.
 */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { Api, endpointsFromEnv } from "./lib/client.ts"
import { runCase, type CaseFile, type Outcome } from "./lib/cases.ts"
import { junit, type Row } from "./lib/junit.ts"

const here = dirname(fileURLToPath(import.meta.url))

function arg(name: string): string | undefined {
  const i = process.argv.indexOf(`--${name}`)
  return i >= 0 ? process.argv[i + 1] : undefined
}

async function pool<T>(items: T[], size: number, fn: (item: T) => Promise<void>): Promise<void> {
  let next = 0
  await Promise.all(
    Array.from({ length: Math.max(1, size) }, async () => {
      while (next < items.length) {
        const item = items[next++]
        if (item !== undefined) await fn(item)
      }
    }),
  )
}

async function main(): Promise<number> {
  const file: CaseFile = JSON.parse(readFileSync(arg("cases") ?? resolve(here, "cases.json"), "utf8"))
  const filter = arg("filter") ? new RegExp(arg("filter") as string) : null
  // --shard 2/3: every third case, starting at the second (round robin over the file's order, so the slow PDF cases spread evenly); the modules skipped as a whole are reported by shard 1
  const shard = /^(\d+)\/(\d+)$/.exec(arg("shard") ?? "1/1")
  if (!shard) throw new Error("--shard wants i/n, e.g. 2/3")
  const [shardIndex, shardCount] = [Number(shard[1]) - 1, Number(shard[2])]
  const cases = file.cases.filter((c, i) => (!filter || filter.test(c.id)) && i % shardCount === shardIndex)
  if (process.argv.includes("--list")) {
    for (const c of cases) console.log(`${c.status === "skip" ? "SKIP" : "RUN "} ${c.id}`)
    return 0
  }
  const api = new Api(endpointsFromEnv(), Number(process.env["E2E_CASE_TIMEOUT_S"] ?? "600") * 1000)
  const email = process.env["TO_EMAIL_ADDRESS"] ?? "fake@example.com"
  const rows: Row[] = []
  const started = Date.now()
  await pool(cases, Number(arg("concurrency") ?? process.env["E2E_CONCURRENCY"] ?? "8"), async (c) => {
    const t0 = Date.now()
    const outcome: Outcome = await runCase(api, c, email)
    const seconds = (Date.now() - t0) / 1000
    rows.push({ classname: `tests.e2e.doc.${c.module}`, name: c.name, seconds, outcome })
    const label = outcome.status.toUpperCase()
    console.log(`${label.padEnd(8)} ${c.id} (${seconds.toFixed(1)} s)${outcome.status === "failed" ? `\n         ${outcome.message.split("\n")[0]}` : ""}`)
  })
  // a module skipped as a whole is one skipped entry with an empty class name, as pytest reports it (only when the whole run is selected)
  if (!filter && shardIndex === 0) {
    for (const m of file.module_skips) rows.push({ classname: "", name: m, seconds: 0, outcome: { status: "skipped", message: "Skipping this module" } })
  }
  const count = (s: string): number => rows.filter((r) => r.outcome.status === s).length
  const seconds = (Date.now() - started) / 1000
  console.log(
    `\n${count("passed")} passed, ${count("failed")} failed, ${count("skipped")} skipped in ${seconds.toFixed(1)} s (concurrency ${arg("concurrency") ?? process.env["E2E_CONCURRENCY"] ?? "8"})`,
  )
  const out = arg("junit")
  if (out) mkdirSync(dirname(resolve(out)), { recursive: true })
  if (out) writeFileSync(out, junit(rows.sort((a, b) => (a.classname + a.name).localeCompare(b.classname + b.name))))
  return count("failed") > 0 ? 1 : 0
}

process.exitCode = await main()
