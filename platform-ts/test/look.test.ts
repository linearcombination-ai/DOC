/** The core's look ops through the real wasm module: the style table and the HTML document, against the files the Python generator made (the same goldens the Rust tests read). */
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { describe, expect, it } from "vitest"
import { loadWasm } from "../src/core/wasm.ts"
import { PROTO } from "./support/stack.ts"

const gold = (name: string): string => readFileSync(join(PROTO, "core/crates/doc-look/tests/golden", name), "utf8")
/** Python prints 12.0 where the core prints 12 (the same CSS value). */
const norm = (s: string): string => s.replace(/(\d)\.0(?!\d)/g, "$1")
const wasm = loadWasm(join(PROTO, "core/pkg"))

const PARTS = [
  { content: '<h1 class="resource-title">Unlocked Literal Bible</h1><p class="line-space"></p>', use_section_visual_separator: true },
  {
    content: '<p class="ulb-chapter-num">1</p><p class="ulb-text"><sup class="vn">1</sup>In the beginning &amp; so on <a href="#x">link</a></p>',
  },
  { content: '<h4 class="tn-note">Note</h4><p class="indented">Indented</p><ul><li class="bullet-3">b</li></ul>', use_section_visual_separator: false },
]
const html = (look: string, layout: string, title1: string, title2: string, book: string): string => {
  const out = JSON.parse(
    wasm.call("job_html", JSON.stringify({ look, layout, book, title1, title2, timestring: "Tue Dec  1 14:03:22 2026", parts: PARTS })),
  ) as {
    ok: boolean
    html: string
  }
  expect(out.ok).toBe(true)
  return out.html
}

describe("look ops of the wasm core", () => {
  it("look_table is the Python's style table (27 styles)", () => {
    const out = JSON.parse(wasm.call("look_table", "{}")) as { ok: boolean; look: { styles: unknown[] } }
    expect(out.ok).toBe(true)
    expect(out.look.styles).toHaveLength(27)
    expect(out.look).toEqual(JSON.parse(gold("look.json")))
  })

  it("job_html: the pdf and proposed documents equal the Python's (after 12.0 to 12), DOC's own header exactly", () => {
    const t1 = "Cebuano: ULB <1>"
    const t2 = 'Lucas & "Juan"'
    expect(norm(html("pdf", "1c", t1, t2, "luk"))).toBe(norm(gold("html-pdf-1c.html")))
    expect(norm(html("proposed", "1c", t1, t2, "luk"))).toBe(norm(gold("html-proposed-1c.html")))
    expect(html("doc", "1c", t1, t2, "luk")).toBe(gold("html-doc-1c.html"))
    expect(html("doc", "1c_c", t1, t2, "luk")).toBe(gold("html-doc-1c_c.html"))
  })

  it("job_html refuses an unknown look with a typed failure", () => {
    const out = JSON.parse(wasm.call("job_html", JSON.stringify({ look: "nope", parts: [] }))) as { ok: boolean; kind: string }
    expect(out).toMatchObject({ ok: false, kind: "input" })
  })
})
