/**
 * The PDF engines, called directly (no Python): Prince (`prince <html> -o <pdf>`) and, as the fallback, WeasyPrint through its command line
 * (`weasyprint <html> <pdf>`). The HTML comes from the core (`job_html`); this module only supervises a child process:
 *  - its own process group, killed whole (`SIGKILL`) and confirmed gone at the stage deadline or when the job is aborted, so the caller can delete the
 *    scratch directory without an engine still writing into it (the same `killGroup` and `confirmGone` the docx runners use);
 *  - a memory ceiling over the whole group (a Prince or WeasyPrint run on a whole book is the biggest allocation of a job), sampled from /proc;
 *  - typed errors: `pdf_unavailable` (permanent: the engine is not installed), `pdf_engine_timeout` and `pdf_engine_memory` (transient: the child was
 *    killed), `pdf_render_failed` (transient: the engine exited with an error or wrote no PDF);
 *  - the output is validated (a PDF header and a plausible size) before it counts as a success.
 * Prince is tried when the request asks for it (DOC's `use_prince`) or the service is set to it; if it is missing or fails the PDF is made with WeasyPrint
 * and `note` says why, which the pipeline turns into a `PdfEngineFallback` finding.
 */
import { spawn } from "node:child_process"
import { readdirSync, readFileSync } from "node:fs"
import { stat } from "node:fs/promises"
import type { Metrics } from "../obs/metrics.ts"
import type { Log } from "../util/log.ts"
import { confirmGone, killGroup, validateDocx } from "./docx.ts"
import { JobError } from "./errors.ts"

export interface PdfOptions {
  /** `prince` or `weasyprint` force an engine; `auto` uses Prince only when the request asks for it (`usePrince`). */
  engine: "auto" | "prince" | "weasyprint"
  princeBin: string
  weasyprintBin: string
  /** Memory ceiling for the engine's process group. */
  memoryCeilingMb: number
  /** How often the supervisor samples the group's resident memory. */
  memoryPollMs?: number
  log: Log
  metrics: Metrics
}

export interface PdfRunInput {
  htmlPath: string
  pdfPath: string
  deadlineMs: number
  signal: AbortSignal
  requestId: string
  /** DOC's `use_prince` request flag. */
  usePrince: boolean
}

export interface PdfReport {
  engine: "prince" | "weasyprint"
  /** Why the engine that made the PDF is not the one asked for ("" when it is). */
  note: string
  wallMs: number
  pid: number
  bytes: number
  /** The highest resident memory sampled over the engine's process group, in kB (0 when it was never sampled). */
  maxRssKb: number
}

type Attempt = { kind: "ok"; wallMs: number; pid: number; maxRssKb: number } | { kind: "missing" } | { kind: "failed"; message: string }

/** Resident memory of every process in a process group, in bytes (Linux /proc). Prince starts its real binary from a wrapper, WeasyPrint may start helpers. */
export function groupRssBytes(pgid: number, procDir = "/proc"): number {
  let total = 0
  let entries: string[] = []
  try {
    entries = readdirSync(procDir)
  } catch {
    return 0
  }
  for (const entry of entries) {
    if (!/^\d+$/.test(entry)) continue
    try {
      const stat = readFileSync(`${procDir}/${entry}/stat`, "utf8")
      // pid (comm) state ppid pgrp ...: comm may hold spaces and parentheses, so count from the last ")"
      const fields = stat.slice(stat.lastIndexOf(")") + 2).split(" ")
      if (Number(fields[2]) !== pgid) continue
      const pages = Number(readFileSync(`${procDir}/${entry}/statm`, "utf8").split(" ")[1])
      if (Number.isFinite(pages)) total += pages * 4096
    } catch {
      // the process ended while it was being read
    }
  }
  return total
}

export class PdfRunner {
  readonly #o: PdfOptions
  constructor(options: PdfOptions) {
    this.#o = options
  }

  /** Make the PDF; see the module comment for the engine order, the fallback and the errors. */
  async run(i: PdfRunInput): Promise<PdfReport> {
    const o = this.#o
    const stop = AbortSignal.any([i.signal, AbortSignal.timeout(i.deadlineMs)])
    const wantPrince = o.engine === "prince" || (o.engine === "auto" && i.usePrince)
    let note = ""
    if (wantPrince) {
      const tried = await this.#attempt("prince", o.princeBin, [i.htmlPath, "-o", i.pdfPath], i, stop)
      if (tried.kind === "ok") return await this.#done("prince", tried, "", i)
      note =
        tried.kind === "missing"
          ? "Prince was asked for but is not installed in this image; the PDF was made with WeasyPrint"
          : `Prince failed (${tried.message}); the PDF was made with WeasyPrint`
      if (tried.kind === "failed") o.log.warn({ reqId: i.requestId, error: tried.message }, "prince failed, falling back to weasyprint")
      o.metrics.inc("doc_pdf_engine_fallbacks_total", { from: "prince", reason: tried.kind })
    }
    const weasy = await this.#attempt("weasyprint", o.weasyprintBin, [i.htmlPath, i.pdfPath], i, stop)
    if (weasy.kind === "ok") return await this.#done("weasyprint", weasy, note, i)
    o.metrics.inc("doc_pdf_jobs_total", { engine: "weasyprint", result: weasy.kind === "missing" ? "unavailable" : "failed" })
    if (weasy.kind === "missing")
      throw new JobError("pdf_unavailable", "PDF output needs Prince or WeasyPrint (the `weasyprint` command), and neither is installed in this image", {
        transient: false,
        detail: { princeBin: o.princeBin, weasyprintBin: o.weasyprintBin },
      })
    throw new JobError("pdf_render_failed", `the PDF could not be made: ${weasy.message}`, { transient: true, detail: { engine: "weasyprint" } })
  }

  async #done(engine: "prince" | "weasyprint", ok: Extract<Attempt, { kind: "ok" }>, note: string, i: PdfRunInput): Promise<PdfReport> {
    const bytes = (await stat(i.pdfPath)).size
    this.#o.metrics.inc("doc_pdf_jobs_total", { engine, result: "ok" })
    return { engine, note, wallMs: ok.wallMs, pid: ok.pid, bytes, maxRssKb: ok.maxRssKb }
  }

  /** One engine run. Ends in `ok` (a valid PDF), `missing` (no such command), `failed` (exit status, no or bad output), or throws when the child was killed. */
  async #attempt(engine: "prince" | "weasyprint", bin: string, args: string[], i: PdfRunInput, stop: AbortSignal): Promise<Attempt> {
    const o = this.#o
    const started = performance.now()
    const child = spawn(bin, args, { stdio: ["ignore", "ignore", "pipe"], detached: true })
    let stderr = ""
    child.stderr.on("data", (chunk: Buffer) => {
      if (stderr.length < 65_536) stderr += chunk.toString("utf8")
    })
    const exit = new Promise<{ code: number | null; signal: NodeJS.Signals | null; missing: boolean }>((resolve) => {
      child.on("error", (e: NodeJS.ErrnoException) => resolve({ code: null, signal: null, missing: e.code === "ENOENT" || e.code === "EACCES" }))
      child.on("close", (code, signal) => resolve({ code, signal, missing: false }))
    })
    const pid = child.pid
    if (pid === undefined) {
      const { missing } = await exit
      return missing ? { kind: "missing" } : { kind: "failed", message: `${engine} could not be started` }
    }
    o.metrics.inc("doc_pdf_engine_events_total", { engine, event: "spawn" })
    let killedBy: "deadline" | "abort" | "memory" | null = null
    let maxRss = 0
    const kill = (why: "deadline" | "abort" | "memory"): void => {
      if (killedBy !== null) return
      killedBy = why
      killGroup(pid)
    }
    const onStop = (): void => kill(i.signal.aborted ? "abort" : "deadline")
    if (stop.aborted) onStop()
    else stop.addEventListener("abort", onStop, { once: true })
    const ceiling = o.memoryCeilingMb * 1024 * 1024
    const poll = setInterval(() => {
      const rss = groupRssBytes(pid)
      if (rss > maxRss) maxRss = rss
      if (ceiling > 0 && rss > ceiling) kill("memory")
    }, o.memoryPollMs ?? 500)
    const { code, signal, missing } = await exit
    clearInterval(poll)
    stop.removeEventListener("abort", onStop)
    await confirmGone(pid)
    const wallMs = Math.round(performance.now() - started)
    if (killedBy !== null) {
      o.metrics.inc("doc_pdf_engine_events_total", { engine, event: killedBy })
      o.log.warn({ pid, engine, killedBy, wallMs, reqId: i.requestId }, "pdf engine killed")
      if (killedBy === "memory")
        throw new JobError("pdf_engine_memory", `${engine} was killed after ${wallMs} ms: it passed the memory ceiling of ${o.memoryCeilingMb} MB`, {
          transient: true,
          detail: { pid, engine, memoryCeilingMb: o.memoryCeilingMb },
        })
      throw new JobError(killedBy === "deadline" ? "pdf_engine_timeout" : "stage_deadline", `${engine} was killed after ${wallMs} ms (${killedBy})`, {
        transient: true,
        detail: { pid, engine, deadlineMs: i.deadlineMs },
      })
    }
    if (missing) return { kind: "missing" }
    if (code !== 0) {
      o.metrics.inc("doc_pdf_engine_events_total", { engine, event: "failed" })
      return { kind: "failed", message: `${engine} exited ${code ?? "none"}${signal ? ` (signal ${signal})` : ""}: ${stderr.trim().slice(-500)}` }
    }
    try {
      await validateDocx(i.pdfPath, "pdf")
    } catch (error) {
      if (error instanceof JobError) return { kind: "failed", message: `${engine} exited 0 but ${error.message}` }
      throw error
    }
    return { kind: "ok", wallMs, pid, maxRssKb: Math.round(maxRss / 1024) }
  }
}
