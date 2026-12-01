/**
 * DOCX_ENGINE: the core's writer through the real wasm module and the job path. `core` makes the document without Python; `compare` runs both writers and
 * fails the job on any difference between the two packages' parts (so a green run is the differential test on this request); the default stays Python.
 */
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { afterEach, describe, expect, it } from "vitest"
import { loadJobConfig } from "../src/jobs/config.ts"
import { CoreThread } from "../src/jobs/corethread.ts"
import { JobCore } from "../src/jobs/jobcore.ts"
import { diffParts, zipParts } from "../src/jobs/zipparts.ts"
import { loadWasm } from "../src/core/wasm.ts"
import { createStack, PROTO, type Stack } from "./support/stack.ts"

const GOLD = join(PROTO, "core/crates/doc-docx/tests")
let s: Stack | undefined
afterEach(async () => {
  await s?.close()
  s = undefined
})

describe("the core's docx op", () => {
  const pkg = join(PROTO, "core/pkg")
  const core = new JobCore(loadWasm(pkg), new CoreThread(pkg))
  const signal = new AbortController().signal

  it("makes the Python generator's parts for a real core output (Matthew), through the core thread", async () => {
    const job = JSON.parse(readFileSync(join(GOLD, "fixtures/matthew-proposed.json"), "utf8")) as {
      book: string
      title1: string
      title2: string
      parts: { content: string }[]
    }
    const out = await core.docx(job, signal)
    expect(out.meta.header_parts).toBeGreaterThan(1)
    expect(diffParts(zipParts(readFileSync(join(GOLD, "golden/matthew-proposed.docx"))), zipParts(out.bytes))).toEqual([])
  })

  it("a bad job is a typed, permanent rejection", async () => {
    await expect(core.docx({ book: "x", title1: "", title2: "", parts: "no" as never }, signal)).rejects.toMatchObject({
      code: "docx_job_rejected",
      transient: false,
    })
  })
})

describe("DOCX_ENGINE on the job path", () => {
  it("defaults to core, and python stays selectable", () => {
    expect(loadJobConfig({}).DOCX_ENGINE).toBe("core")
    expect(loadJobConfig({ DOCX_ENGINE: "python" }).DOCX_ENGINE).toBe("python")
  })

  it.each(["core", "compare"])(
    "DOCX_ENGINE=%s: a valid docx is placed (compare: and it is identical to the Python generator's, part by part)",
    async (engine) => {
      s = await createStack({ env: { DOCX_ENGINE: engine } })
      await s.startWorker()
      const posted = await s.post()
      expect(posted.status).toBe(200)
      const done = await s.waitFor(String(posted.json["task_id"]))
      expect(done.last["state"]).toBe("SUCCESS")
      const key = String(done.last["result"])
      const bytes = readFileSync(join(s.dirs.out, `${key}.docx`))
      expect(bytes.subarray(0, 2).toString()).toBe("PK")
      expect(zipParts(bytes).map((p) => p.name)).toContain("word/document.xml")
    },
    90_000,
  )
})
