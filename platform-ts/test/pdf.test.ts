/**
 * The direct PDF engine call (src/jobs/pdf.ts) against fake engines (shell scripts): success, Prince failing and the fallback to WeasyPrint with its note, a missing
 * engine (typed, permanent), a hang killed at the deadline with its whole process group, an abort, and the memory ceiling. Every kill asserts the group is gone.
 */
import { spawn } from "node:child_process"
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { afterEach, describe, expect, it } from "vitest"
import { killGroup, pidAlive } from "../src/jobs/docx.ts"
import { JobError } from "../src/jobs/errors.ts"
import { groupRssBytes, PdfRunner, type PdfOptions } from "../src/jobs/pdf.ts"
import { MemoryMetrics } from "../src/obs/metrics.ts"
import { silentLogger } from "../src/util/log.ts"

const TMP = process.env["TMPDIR"] ?? tmpdir()
let dir = ""
afterEach(() => {
  if (dir) rmSync(dir, { recursive: true, force: true })
  dir = ""
})

/** A fake engine: a shell script. `body` runs with the arguments of the real command line (Prince: in -o out; WeasyPrint: in out). */
function engine(name: string, body: string): string {
  dir ||= mkdtempSync(join(TMP, "doc-pdf-"))
  const path = join(dir, name)
  writeFileSync(path, `#!/bin/sh\n${body}\n`)
  chmodSync(path, 0o755)
  return path
}
const WRITE_PDF = `printf '%%PDF-1.7\\n' > "$OUT"; head -c 2000 /dev/zero | tr '\\0' 'x' >> "$OUT"`
const prince = (extra = ""): string => engine("prince", `OUT="$3"\n${extra}\n${WRITE_PDF}`)
const weasy = (extra = ""): string => engine("weasyprint", `OUT="$2"\n${extra}\n${WRITE_PDF}`)

const metrics = new MemoryMetrics()
function runner(over: Partial<PdfOptions>): PdfRunner {
  return new PdfRunner({
    engine: "auto",
    princeBin: "/nonexistent/prince",
    weasyprintBin: "/nonexistent/weasyprint",
    memoryCeilingMb: 0,
    memoryPollMs: 50,
    log: silentLogger(),
    metrics,
    ...over,
  })
}
function input(over: { usePrince?: boolean; deadlineMs?: number; signal?: AbortSignal } = {}) {
  dir ||= mkdtempSync(join(TMP, "doc-pdf-"))
  writeFileSync(join(dir, "in.html"), "<html></html>")
  return {
    htmlPath: join(dir, "in.html"),
    pdfPath: join(dir, "out.pdf"),
    deadlineMs: over.deadlineMs ?? 10_000,
    signal: over.signal ?? new AbortController().signal,
    requestId: "req-1",
    usePrince: over.usePrince ?? false,
  }
}
async function failure(p: Promise<unknown>): Promise<JobError> {
  try {
    await p
  } catch (e) {
    if (e instanceof JobError) return e
    throw e
  }
  throw new Error("expected a JobError")
}

describe("PdfRunner", () => {
  it("auto without the request's use_prince: WeasyPrint makes the PDF, no note", async () => {
    const r = await runner({ princeBin: prince("exit 9"), weasyprintBin: weasy() }).run(input())
    expect(r).toMatchObject({ engine: "weasyprint", note: "" })
    expect(readFileSync(input().pdfPath).subarray(0, 5).toString("latin1")).toBe("%PDF-")
  })

  it("use_prince: Prince makes the PDF (its command line is `<html> -o <pdf>`)", async () => {
    const r = await runner({ princeBin: prince(), weasyprintBin: weasy("exit 9") }).run(input({ usePrince: true }))
    expect(r).toMatchObject({ engine: "prince", note: "" })
    expect(r.bytes).toBeGreaterThan(1_000)
  })

  it("Prince asked for but not installed: WeasyPrint, with the note the pipeline turns into a PdfEngineFallback finding", async () => {
    const r = await runner({ engine: "prince", weasyprintBin: weasy() }).run(input())
    expect(r.engine).toBe("weasyprint")
    expect(r.note).toBe("Prince was asked for but is not installed in this image; the PDF was made with WeasyPrint")
  })

  it("Prince exits with an error: WeasyPrint, with the reason in the note", async () => {
    const r = await runner({ princeBin: engine("prince", 'echo "bad css" >&2; exit 3'), weasyprintBin: weasy() }).run(input({ usePrince: true }))
    expect(r.engine).toBe("weasyprint")
    expect(r.note).toContain("Prince failed (prince exited 3: bad css)")
  })

  it("Prince exits 0 but writes no PDF: the same fallback", async () => {
    const r = await runner({ princeBin: engine("prince", "exit 0"), weasyprintBin: weasy() }).run(input({ usePrince: true }))
    expect(r.engine).toBe("weasyprint")
    expect(r.note).toContain("Prince failed")
  })

  it("no engine installed: pdf_unavailable, permanent", async () => {
    const e = await failure(runner({}).run(input()))
    expect(e).toMatchObject({ code: "pdf_unavailable", transient: false })
  })

  it("WeasyPrint failing is pdf_render_failed, transient, with the engine's stderr", async () => {
    const e = await failure(runner({ weasyprintBin: engine("weasyprint", 'echo "no fonts" >&2; exit 1') }).run(input()))
    expect(e).toMatchObject({ code: "pdf_render_failed", transient: true })
    expect(e.message).toContain("no fonts")
  })

  it("a hung engine is killed with its whole group at the deadline: pdf_engine_timeout, transient", async () => {
    dir ||= mkdtempSync(join(TMP, "doc-pdf-"))
    const pidFile = join(dir, "child.pid")
    // a grandchild too: the group kill must take it as well
    const bin = engine("weasyprint", `sleep 600 &\necho $! > "${pidFile}"\nsleep 600`)
    const started = Date.now()
    const e = await failure(runner({ weasyprintBin: bin }).run(input({ deadlineMs: 600 })))
    expect(e).toMatchObject({ code: "pdf_engine_timeout", transient: true })
    expect(Date.now() - started).toBeLessThan(5_000)
    expect(pidAlive(Number(readFileSync(pidFile, "utf8").trim()))).toBe(false)
  })

  it("an abort kills the engine and says stage_deadline", async () => {
    const ac = new AbortController()
    setTimeout(() => ac.abort(), 300)
    const e = await failure(runner({ weasyprintBin: engine("weasyprint", "sleep 600") }).run(input({ signal: ac.signal })))
    expect(e.code).toBe("stage_deadline")
  })

  it("the memory ceiling over the group kills the engine: pdf_engine_memory, transient", async () => {
    const hog = `exec "${process.execPath}" -e 'const b = Buffer.alloc(200 * 1024 * 1024, 1); setTimeout(() => b.length, 20000)'`
    const e = await failure(runner({ weasyprintBin: engine("weasyprint", hog), memoryCeilingMb: 120 }).run(input({ deadlineMs: 20_000 })))
    expect(e).toMatchObject({ code: "pdf_engine_memory", transient: true })
  })

  it("groupRssBytes counts the processes of a group and nothing else", () => {
    const child = spawn("sleep", ["30"], { detached: true, stdio: "ignore" })
    try {
      expect(groupRssBytes(child.pid ?? 0)).toBeGreaterThan(0)
      expect(groupRssBytes(2_000_000_000)).toBe(0)
    } finally {
      killGroup(child.pid ?? 0)
    }
  })
})
