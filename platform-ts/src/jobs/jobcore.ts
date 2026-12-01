/** The document-job ops of the core (`job_key`, `job_parse`, `job_assemble`), typed once. Key runs inline (microseconds); parse and assemble run on the core thread. */
import { z } from "zod"
import type { CoreThread } from "./corethread.ts"
import { JobError } from "./errors.ts"

interface WasmModule {
  call(op: string, input: string): string
}

const Loose = z.record(z.string(), z.unknown())
const Fail = z.object({ ok: z.literal(false), kind: z.string(), error: z.string().optional(), violations: z.array(z.unknown()).optional() })

const KeyOut = z.union([z.object({ ok: z.literal(true), key: z.string(), layout: z.string() }), Fail])
const ParseOut = z.union([z.object({ ok: z.literal(true), books: Loose, findings: z.array(Loose), title1: z.string(), title2: z.string() }), Fail])
const AssembleOut = z.union([z.object({ ok: z.literal(true), key: z.string(), layout: z.string(), parts: z.array(Loose), findings: z.array(Loose) }), Fail])

const HtmlOut = z.union([z.object({ ok: z.literal(true), html: z.string() }), Fail])

/** What the core needs to write the HTML document of a request (the `html` format, and the source of the PDF). */
export interface HtmlInput {
  /** `doc`: DOC's own header and CSS around the parts; `proposed`: the proposed look's skeleton and CSS; `pdf`: the docx's look as a PDF source. */
  look: "doc" | "proposed" | "pdf"
  /** DOC's `assembly_layout_kind` (the compact layouts use the compact header). */
  layout: string
  book: string
  title1: string
  title2: string
  /** What Python's `datetime.now().ctime()` gave: the `doc` look prints it in its header ("generated on ..."). */
  timestring: string
  parts: { content: string; use_section_visual_separator?: unknown }[]
}

/** What the core's docx writer takes: the same fields the Python seam's `DocxJob` carries for a docx. */
export interface DocxInput {
  book: string
  title1: string
  title2: string
  parts: { content: string }[]
}

export interface DocxMeta {
  warnings: string[]
  paragraphs: number
  sections: number
  header_parts: number
  links_external: number
  links_internal: number
}

const DocxMetaOut = z.object({
  ok: z.literal(true),
  warnings: z.array(z.string()),
  paragraphs: z.number(),
  sections: z.number(),
  header_parts: z.number(),
  links_external: z.number(),
  links_internal: z.number(),
})

export type Finding = z.infer<typeof Loose>
export type RequestKey = { ok: true; key: string; layout: string } | { ok: false; violations: unknown[]; message: string }

export class JobCore {
  readonly #wasm: WasmModule
  readonly #thread: CoreThread
  constructor(wasm: WasmModule, thread: CoreThread) {
    this.#wasm = wasm
    this.#thread = thread
  }

  /** Validate a request the way DOC's pydantic model does and compute its cache key. */
  key(request: unknown): RequestKey {
    const out = KeyOut.parse(JSON.parse(this.#wasm.call("job_key", JSON.stringify(request))))
    if (out.ok) return out
    if (out.kind === "violations") return { ok: false, violations: out.violations ?? [], message: JSON.stringify(out.violations ?? []) }
    throw new JobError("core_failure", `core job_key: ${out.error ?? out.kind}`, { transient: false })
  }

  async parse(input: unknown, signal: AbortSignal): Promise<{ books: Record<string, unknown>; findings: Finding[]; title1: string; title2: string }> {
    const out = ParseOut.parse(JSON.parse(await this.#thread.call("job_parse", JSON.stringify(input), signal)))
    if (out.ok) return out
    throw new JobError("core_failure", `a resource could not be read (${out.kind}): ${out.error ?? ""}`, { transient: false, detail: { kind: out.kind } })
  }

  async assemble(input: unknown, signal: AbortSignal): Promise<{ key: string; layout: string; parts: Record<string, unknown>[]; findings: Finding[] }> {
    const out = AssembleOut.parse(JSON.parse(await this.#thread.call("job_assemble", JSON.stringify(input), signal)))
    if (out.ok) return out
    if (out.kind === "violations")
      throw new JobError("invalid_request", `the request is not valid: ${JSON.stringify(out.violations ?? [])}`, { transient: false })
    throw new JobError("core_failure", `the interleaver failed (${out.kind}): ${out.error ?? ""}`, { transient: false, detail: { kind: out.kind } })
  }

  /** The HTML document of a request, made by the core (the same text the Python seam wrote). */
  async html(input: HtmlInput, signal: AbortSignal): Promise<string> {
    const out = HtmlOut.parse(JSON.parse(await this.#thread.call("job_html", JSON.stringify(input), signal)))
    if (out.ok) return out.html
    throw new JobError("core_failure", `the HTML document could not be made (${out.kind}): ${out.error ?? ""}`, {
      transient: false,
      detail: { kind: out.kind },
    })
  }

  /**
   * The .docx made by the core's writer. The op's answer is a frame (a zero byte, a 4-byte big-endian length, that many bytes of JSON metadata, the zip), or, on
   * failure, JSON text. `input` problems are permanent, anything else the writer could not do is transient like the Python generator's render failures.
   */
  async docx(input: DocxInput, signal: AbortSignal): Promise<{ bytes: Uint8Array; meta: DocxMeta }> {
    const out = await this.#thread.callBytes("job_docx", JSON.stringify(input), signal)
    if (out[0] === 0 && out.length > 4) {
      const view = new DataView(out.buffer, out.byteOffset, out.byteLength)
      const length = view.getUint32(0)
      const meta = DocxMetaOut.parse(JSON.parse(Buffer.from(out.subarray(4, 4 + length)).toString("utf8")))
      return { bytes: out.subarray(4 + length), meta }
    }
    const failure = Fail.parse(JSON.parse(Buffer.from(out).toString("utf8")))
    if (failure.kind === "input")
      throw new JobError("docx_job_rejected", `the docx writer rejected the job: ${failure.error ?? ""}`, { transient: false, detail: { kind: failure.kind } })
    throw new JobError("docx_render_failed", `the document generator failed: ${failure.error ?? failure.kind}`, {
      transient: true,
      detail: { kind: failure.kind },
    })
  }
}
