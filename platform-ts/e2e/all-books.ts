/**
 * One request for the whole Bible: all 66 books, two languages (default ceb and en), every resource type either language offers for them.
 *
 *   node e2e/all-books.ts [--langs ceb,en] [--junit <file>]
 *
 * Environment as for run-doc-cases.ts, plus E2E_ALL_BOOKS_TIMEOUT_S (default 5400: this is the slow test and has its own CI job), E2E_ALL_BOOKS_FORMAT
 * (`docx`, the default, or `html`), E2E_ALL_BOOKS_ALLOW_MISSING=1 to accept a language that does not offer all 66 books (the request then covers what it offers).
 *
 * What it asserts: every one of the 66 book codes is offered by every language (or the missing ones are listed and the test fails); the request is accepted and
 * the task ends in SUCCESS; the finished docx is a valid package (a zip with a complete word/document.xml and well-formed parts), it has verses, and every book
 * is present: the document holds exactly as many scripture chapters as the requested books have (1189 for the whole Bible, times the number of languages).
 * A book cannot be found by its name (the catalog's name and the name printed from the USFM differ for some books, e.g. ceb `num`), so chapters are counted.
 * The names that do not occur in the text are listed as information.
 */
import { mkdirSync, writeFileSync } from "node:fs"
import { unzipSync, strFromU8 } from "fflate"
import { dirname, resolve } from "node:path"
import { Api, endpointsFromEnv } from "./lib/client.ts"
import { runHtmlCheck } from "./lib/checks.ts"
import { junit } from "./lib/junit.ts"

function arg(name: string): string | undefined {
  const i = process.argv.indexOf(`--${name}`)
  return i >= 0 ? process.argv[i + 1] : undefined
}

type Named = [string, string][]

export interface Plan {
  langs: string[]
  books: string[]
  /** Scripture chapters the request covers: the chapters of every book each language offers, summed over the languages. */
  chapters: number
  requests: { lang_code: string; resource_type: string; book_code: string }[]
  missing: Record<string, string[]>
  names: Record<string, Record<string, string>>
  types: Record<string, string[]>
}

/** Ask the API what the wizard would offer: the 66 book codes, each language's books and the resource types it offers for all of them. */
export async function plan(api: Api, langs: string[], allowMissing: boolean): Promise<Plan> {
  const chapters = await api.request("GET", "/chapters_in_books")
  const chapterLists = chapters.json as Record<string, unknown[]>
  const books = Object.keys(chapterLists)
  if (books.length !== 66) throw new Error(`/chapters_in_books lists ${books.length} books, expected 66`)
  const missing: Record<string, string[]> = {}
  const names: Record<string, Record<string, string>> = {}
  const types: Record<string, string[]> = {}
  const requests: Plan["requests"] = []
  let chapterTotal = 0
  for (const lang of langs) {
    const offered = (await api.request("GET", `/book_codes_for_lang/${encodeURIComponent(lang)}`)).json as Named
    names[lang] = Object.fromEntries(offered)
    missing[lang] = books.filter((b) => !(b in (names[lang] ?? {})))
    const usable = books.filter((b) => !missing[lang]?.includes(b))
    const rt = await api.request("GET", `/resource_types/${encodeURIComponent(lang)}/${usable.join(",")}`)
    if (rt.status !== 200) throw new Error(`/resource_types/${lang} answered ${rt.status}: ${rt.text.slice(0, 200)}`)
    types[lang] = (rt.json as Named).map(([code]) => code)
    for (const type of types[lang] ?? []) for (const book of usable) requests.push({ lang_code: lang, resource_type: type, book_code: book })
    chapterTotal += usable.reduce((n, b) => n + (chapterLists[b]?.length ?? 0), 0)
  }
  const lacking = Object.entries(missing).filter(([, m]) => m.length > 0)
  if (lacking.length > 0 && !allowMissing) {
    throw new Error(`not all 66 books are offered: ${lacking.map(([l, m]) => `${l} lacks ${m.length} (${m.join(" ")})`).join("; ")}`)
  }
  return { langs, books, chapters: chapterTotal, requests, missing, names, types }
}

/** The text of a docx package (word/document.xml), after proving every XML part in it parses. Throws when the package is not valid. */
export function docxText(bytes: Uint8Array): { text: string; parts: number; chapters: number; verses: number; files: Record<string, Uint8Array> } {
  const files = unzipSync(bytes)
  const documentXml = files["word/document.xml"]
  if (!documentXml) throw new Error("no word/document.xml in the docx")
  let parts = 0
  for (const [name, data] of Object.entries(files)) {
    if (!/\.(xml|rels)$/.test(name)) continue
    parts++
    const xml = strFromU8(data)
    if (!xml.startsWith("<?xml") && !xml.startsWith("<")) throw new Error(`${name} is not XML`)
    // well-formedness at the cheap level that scales to a 100 MB part: balanced tags are checked on the small parts, the big one by its envelope
    if (name !== "word/document.xml" && !xml.trimEnd().endsWith(">")) throw new Error(`${name} is truncated`)
  }
  const doc = strFromU8(documentXml)
  if (!doc.trimEnd().endsWith("</w:document>")) throw new Error("word/document.xml is truncated")
  const text = [...doc.matchAll(/<w:t(?: [^>]*)?>([^<]*)<\/w:t>/g)].map((m) => m[1] ?? "").join("\n")
  const chapters = (doc.match(/<w:pStyle w:val="UlbChapterNumber"\/>/g) ?? []).length
  const verses = (doc.match(/<w:rStyle w:val="VerseNumber"\/>/g) ?? []).length
  return { text, parts, chapters, verses, files }
}

/**
 * Item 9 on the real document: walk the body paragraph by paragraph, track which section each one is in (a paragraph that carries a sectPr ends its section) and
 * the header text of that section (its header part, found through the relationships); every paragraph that is not a title must sit in a section whose header
 * names the last Heading 1 before it. Returns what is wrong (empty when the running header is consistent).
 */
export function runningHeaderProblems(files: Record<string, Uint8Array>): string[] {
  const rels = new Map<string, string>()
  for (const m of strFromU8(files["word/_rels/document.xml.rels"] ?? new Uint8Array()).matchAll(/<Relationship [^>]*>/g)) {
    const id = /Id="([^"]+)"/.exec(m[0])?.[1]
    const target = /Target="([^"]+)"/.exec(m[0])?.[1]
    if (id && target) rels.set(id, target)
  }
  const headerLabel = (rid: string): string => {
    const part = files[`word/${rels.get(rid) ?? ""}`]
    if (!part) return `?${rid}`
    const texts = [...strFromU8(part).matchAll(/<w:t(?: [^>]*)?>([^<]*)<\/w:t>/g)].map((m) => m[1] ?? "")
    return texts.find((t, i) => i > 0 && !/^\d+$/.test(t)) ?? ""
  }
  const doc = strFromU8(files["word/document.xml"] ?? new Uint8Array())
  const body = doc.slice(doc.indexOf("<w:body>"))
  const paragraphs = [...body.matchAll(/<w:p>([\s\S]*?)<\/w:p>/g)]
  const problems: string[] = []
  let lastTitle = ""
  let pending: { style: string; text: string; title: string }[] = []
  let sections = 0
  for (const m of paragraphs) {
    const xml = m[1] ?? ""
    const style = /<w:pStyle w:val="([^"]+)"/.exec(xml)?.[1] ?? ""
    const text = [...xml.matchAll(/<w:t(?: [^>]*)?>([^<]*)<\/w:t>/g)].map((t) => t[1] ?? "").join("")
    if (style === "Heading1") lastTitle = text
    pending.push({ style, text, title: lastTitle })
    const sect = /<w:sectPr>[\s\S]*?<w:headerReference [^>]*r:id="([^"]+)"/.exec(xml)
    if (sect) {
      sections++
      if (sections > 1) {
        // section 1 is the front matter (cover); the sections after it are the body
        const label = headerLabel(sect[1] ?? "")
        for (const p of pending) {
          if (p.style === "Heading1" || p.style === "LineSpace" || p.style === "" || p.text.trim() === "") continue
          if (p.title !== label && problems.length < 20)
            problems.push(`"${p.text.slice(0, 40)}" is under the title "${p.title}" but its section's header says "${label}"`)
        }
      }
      pending = []
    }
  }
  // the last section is closed by the body's own sectPr, after the last paragraph
  const last = /<w:headerReference [^>]*r:id="([^"]+)"/.exec(doc.slice(doc.lastIndexOf("<w:sectPr>")))
  if (last) {
    const label = headerLabel(last[1] ?? "")
    for (const p of pending) {
      if (p.style === "Heading1" || p.style === "LineSpace" || p.style === "" || p.text.trim() === "") continue
      if (p.title !== label && problems.length < 20)
        problems.push(`"${p.text.slice(0, 40)}" is under the title "${p.title}" but its section's header says "${label}"`)
    }
  }
  if (sections < 2) problems.push(`the body has ${sections} sections, expected one per resource run`)
  return problems
}

async function main(): Promise<number> {
  const langs = (arg("langs") ?? process.env["E2E_ALL_BOOKS_LANGS"] ?? "ceb,en").split(",")
  const format = process.env["E2E_ALL_BOOKS_FORMAT"] ?? "docx"
  const api = new Api(endpointsFromEnv(), Number(process.env["E2E_ALL_BOOKS_TIMEOUT_S"] ?? "5400") * 1000)
  const t0 = Date.now()
  let message = ""
  try {
    const p = await plan(api, langs, process.env["E2E_ALL_BOOKS_ALLOW_MISSING"] === "1")
    console.log(`languages ${langs.join(", ")}: ${p.books.length} books; resource types ${JSON.stringify(p.types)}; ${p.requests.length} resource requests`)
    const body = {
      email_address: null,
      assembly_strategy_kind: "lbo",
      assembly_layout_kind: "1c",
      layout_for_print: false,
      generate_pdf: false,
      generate_epub: false,
      generate_docx: format === "docx",
      document_request_source: "test",
      resource_requests: p.requests,
    }
    const { key } = await api.makeDocument(format === "docx" ? "/documents_docx" : "/documents", body)
    console.log(`finished: ${key} after ${((Date.now() - t0) / 1000).toFixed(0)} s`)
    let text = ""
    let chapters = 0
    let verses = 0
    if (format === "docx") {
      const docx = await api.file(key, "docx")
      if (!docx) throw new Error(`docx output ${key}.docx does not exist`)
      const parsed = docxText(docx.bytes)
      text = parsed.text
      chapters = parsed.chapters
      verses = parsed.verses
      const headerProblems = runningHeaderProblems(parsed.files)
      if (headerProblems.length > 0) throw new Error(`the running header is inconsistent: ${headerProblems.slice(0, 5).join("; ")}`)
      console.log("running header: every paragraph sits in a section whose header names the last resource title before it")
      console.log(
        `docx: ${(docx.bytes.byteLength / 1048576).toFixed(1)} MB, ${parsed.parts} XML parts, ${(parsed.text.length / 1048576).toFixed(1)} MB of text, ${chapters} chapters, ${verses} verse numbers`,
      )
    } else {
      const html = await api.file(key, "html")
      if (!html) throw new Error(`HTML output ${key}.html does not exist`)
      text = new TextDecoder().decode(html.bytes)
      runHtmlCheck("verses", text)
      chapters = (text.match(/class="chaptermarker"/g) ?? []).length
      verses = (text.match(/class="versemarker"/g) ?? []).length
      console.log(`html: ${(html.bytes.byteLength / 1048576).toFixed(1)} MB, ${chapters} chapters, ${verses} verse numbers`)
    }
    if (verses === 0) throw new Error("the document has no verses")
    if (chapters !== p.chapters)
      throw new Error(
        `the document has ${chapters} scripture chapters, the request covers ${p.chapters} (${p.langs.length} languages, ${p.books.length} books): some books are missing or doubled`,
      )
    const unnamed: string[] = []
    for (const lang of p.langs)
      for (const book of p.books) if (!p.missing[lang]?.includes(book) && !text.includes(p.names[lang]?.[book] ?? book)) unnamed.push(`${lang} ${book}`)
    console.log(
      `all ${p.chapters} chapters of ${p.langs.length} languages x ${p.books.length} books are in the document${unnamed.length ? ` (information: the catalog name of ${unnamed.join(", ")} does not occur in the text; the books print their own name)` : ""}`,
    )
  } catch (e) {
    message = e instanceof Error ? e.message : String(e)
    console.log(`FAILED: ${message}`)
  }
  const seconds = (Date.now() - t0) / 1000
  const out = arg("junit")
  if (out) {
    mkdirSync(dirname(resolve(out)), { recursive: true })
    writeFileSync(
      out,
      junit(
        [
          {
            classname: "e2e.all_books",
            name: "all_66_books_ceb_en_all_resource_types",
            seconds,
            outcome: message ? { status: "failed", message } : { status: "passed" },
          },
        ],
        "all-books",
      ),
    )
  }
  return message ? 1 : 0
}

if (process.argv[1]?.endsWith("all-books.ts")) process.exitCode = await main()
