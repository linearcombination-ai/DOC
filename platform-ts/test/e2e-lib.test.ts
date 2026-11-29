/** The native end-to-end suite's own library (e2e/lib, e2e/all-books.ts): the ported check helpers, the case runner against a fake API, the junit writer, the plan. */
import { createServer, type Server } from "node:http"
import type { AddressInfo } from "node:net"
import { readFileSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { zipSync, strToU8 } from "fflate"
import { afterAll, beforeAll, describe, expect, it } from "vitest"
import { Api } from "../e2e/lib/client.ts"
import { bodyOf, checkWithBody, checkWithVerses, checkWithoutVerses, isWithinDistance } from "../e2e/lib/checks.ts"
import { runCase, type Case, type CaseFile } from "../e2e/lib/cases.ts"
import { junit } from "../e2e/lib/junit.ts"
import { execFileSync } from "node:child_process"
import { mkdtempSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { unzipSync } from "fflate"
import { docxText, plan, runningHeaderProblems } from "../e2e/all-books.ts"

const here = dirname(fileURLToPath(import.meta.url))

describe("the ported helpers of tests/shared/utils.py", () => {
  const withVerses = '<html><body><span class="versemarker">1</span> text</body></html>'
  it("finds the body and its verse markers", () => {
    expect(bodyOf(withVerses)).toContain("versemarker")
    expect(() => checkWithVerses(withVerses)).not.toThrow()
    expect(() => checkWithVerses("<html><body><p>no verses</p></body></html>")).toThrow("No verses")
    expect(() => checkWithVerses("<html>no body</html>")).toThrow("Body not found")
  })
  it("without-verses fails on class=verse only", () => {
    expect(() => checkWithoutVerses("<body><p>x</p></body>")).not.toThrow()
    expect(() => checkWithoutVerses('<body><span class="verse">1</span></body>')).toThrow()
  })
  it("with-body wants something other than white space between the body tags", () => {
    expect(() => checkWithBody("<body>\n x \n</body>")).not.toThrow()
    expect(() => checkWithBody("<body>  \n </body>")).toThrow()
  })
  it("is_within_distance: both found and close enough", () => {
    expect(isWithinDistance("aaa bbb", "aaa", "bbb", 4)).toBe(true)
    expect(isWithinDistance("aaa bbb", "aaa", "bbb", 3)).toBe(false)
    expect(isWithinDistance("aaa", "aaa", "bbb", 100)).toBe(false)
  })
})

describe("cases.json", () => {
  const file: CaseFile = JSON.parse(readFileSync(resolve(here, "../e2e/cases.json"), "utf8"))
  it("has DOC's selection: 454 collected tests, 334 to run, 120 skipped, 4 modules skipped whole", () => {
    expect(file.cases.length).toBe(454)
    expect(file.cases.filter((c) => c.status === "run").length).toBe(334)
    expect(file.cases.filter((c) => c.status === "skip").length).toBe(120)
    expect(file.module_skips.length).toBe(4)
  })
  it("every case that runs has a request and a check, and ids are unique", () => {
    const ids = new Set(file.cases.map((c) => c.id))
    expect(ids.size).toBe(file.cases.length)
    for (const c of file.cases.filter((x) => x.status === "run")) {
      expect(c.steps.length, c.id).toBeGreaterThan(0)
      expect(
        c.steps.some((s) => s.op === "post" || s.op === "get"),
        c.id,
      ).toBe(true)
    }
  })
})

describe("the runner against a fake API and file server", () => {
  let server: Server
  let api: Api
  let polls = 0
  const html = '<html><body><span class="versemarker">1</span></body></html>'
  beforeAll(async () => {
    server = createServer((req, res) => {
      const url = req.url ?? ""
      const send = (code: number, body: string, type = "application/json"): void => {
        res.writeHead(code, { "content-type": type })
        res.end(body)
      }
      if (req.method === "POST" && url === "/documents") return send(200, '{"task_id":"t1"}')
      if (req.method === "POST" && url === "/broken") return send(200, '{"task_id":"t2"}')
      if (url === "/task_status/t1") return send(200, ++polls < 3 ? '{"state":"Parsing asset files"}' : '{"state":"SUCCESS","result":"k1"}')
      if (url === "/task_status/t2") return send(200, '{"state":"FAILURE"}')
      if (url === "/k1.html") return send(200, html, "text/html")
      if (url === "/k1.docx") return send(200, "PK", "application/octet-stream")
      if (url === "/language_codes_and_names") return send(200, '[["en","English"]]')
      send(404, "{}")
    })
    await new Promise<void>((r) => server.listen(0, "127.0.0.1", r))
    const base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`
    api = new Api({ api: base, files: base }, 5000)
  })
  afterAll(() => server.close())

  const post: Case = {
    module: "m",
    name: "n",
    id: "i",
    status: "run",
    steps: [
      { op: "post", path: "/documents", json: { email_address: "$TO_EMAIL_ADDRESS" } },
      { op: "check", kind: "verses", suffix: "html", poll_seconds: 4 },
    ],
  }
  it("posts, polls to SUCCESS, finds the file and runs the check", async () => {
    expect(await runCase(api, post, "a@b.c")).toEqual({ status: "passed" })
  })
  it("a docx result only needs the file to exist", async () => {
    const c: Case = {
      ...post,
      steps: [
        { op: "post", path: "/documents", json: {} },
        { op: "check", kind: "result", suffix: "docx", poll_seconds: 4 },
      ],
    }
    expect((await runCase(api, c, "a@b.c")).status).toBe("passed")
  })
  it("a FAILURE state fails the case with a message", async () => {
    const c: Case = {
      ...post,
      steps: [
        { op: "post", path: "/broken", json: {} },
        { op: "check", kind: "verses", suffix: "html", poll_seconds: 4 },
      ],
    }
    const out = await runCase(api, c, "a@b.c")
    expect(out.status).toBe("failed")
    expect(out.status === "failed" && out.message).toContain("FAILURE")
  })
  it("a file that is not on the file server fails the case", async () => {
    const c: Case = {
      ...post,
      steps: [
        { op: "post", path: "/documents", json: {} },
        { op: "check", kind: "result", suffix: "pdf", poll_seconds: 4 },
      ],
    }
    expect((await runCase(api, c, "a@b.c")).status).toBe("failed")
  })
  it("GET steps check status and a non-empty JSON body", async () => {
    const c: Case = { ...post, steps: [{ op: "get", path: "/language_codes_and_names" }, { op: "assert_status", status: 200 }, { op: "assert_json_truthy" }] }
    expect((await runCase(api, c, "a@b.c")).status).toBe("passed")
    const bad: Case = {
      ...post,
      steps: [
        { op: "get", path: "/nope" },
        { op: "assert_status", status: 200 },
      ],
    }
    expect((await runCase(api, bad, "a@b.c")).status).toBe("failed")
  })
  it("a skipped case is not run", async () => {
    expect((await runCase(api, { ...post, status: "skip" }, "a@b.c")).status).toBe("skipped")
  })
})

describe("junit", () => {
  it("writes pytest's shape: class name, name, skipped and failure children, escaped", () => {
    const xml = junit([
      { classname: "tests.e2e.doc.test_a", name: "test_x[a-b]", seconds: 1.5, outcome: { status: "passed" } },
      { classname: "tests.e2e.doc.test_a", name: "test_y", seconds: 0, outcome: { status: "skipped", message: "s" } },
      { classname: "", name: "tests.e2e.doc.test_mod", seconds: 0, outcome: { status: "failed", message: 'a < b & "c"' } },
    ])
    expect(xml).toContain('<testcase classname="tests.e2e.doc.test_a" name="test_x[a-b]" time="1.500"/>')
    expect(xml).toContain("<skipped")
    expect(xml).toContain('message="a &lt; b &amp; &quot;c&quot;"')
    expect(xml).toContain('tests="3"')
  })
})

describe("all-books", () => {
  it("builds the request from what the wizard offers: every book of every language times every resource type", async () => {
    const fake = {
      request: async (_m: string, path: string) => {
        if (path === "/chapters_in_books")
          return { status: 200, text: "", json: Object.fromEntries(Array.from({ length: 66 }, (_, i) => [`b${String(i).padStart(2, "0")}`, [1]])) }
        if (path.startsWith("/book_codes_for_lang/"))
          return { status: 200, text: "", json: Array.from({ length: 66 }, (_, i) => [`b${String(i).padStart(2, "0")}`, `Book ${i}`]) }
        return {
          status: 200,
          text: "",
          json: [
            ["ulb", "ULB"],
            ["tn", "TN"],
          ],
        }
      },
    } as unknown as Api
    const p = await plan(fake, ["ceb", "en"], false)
    expect(p.books.length).toBe(66)
    expect(p.requests.length).toBe(66 * 2 * 2)
    expect(new Set(p.requests.map((r) => r.lang_code))).toEqual(new Set(["ceb", "en"]))
  })
  it("fails when a language does not offer all 66 books (unless allowed)", async () => {
    const fake = {
      request: async (_m: string, path: string) => {
        if (path === "/chapters_in_books")
          return { status: 200, text: "", json: Object.fromEntries(Array.from({ length: 66 }, (_, i) => [`b${String(i).padStart(2, "0")}`, [1]])) }
        if (path.startsWith("/book_codes_for_lang/")) return { status: 200, text: "", json: [["b00", "Book 0"]] }
        return { status: 200, text: "", json: [["ulb", "ULB"]] }
      },
    } as unknown as Api
    await expect(plan(fake, ["ceb"], false)).rejects.toThrow("not all 66 books")
    expect((await plan(fake, ["ceb"], true)).requests.length).toBe(1)
  })
  it("reads the text of a valid docx and rejects a truncated one", () => {
    const doc = '<?xml version="1.0"?><w:document><w:body><w:p><w:r><w:t>Lucas</w:t></w:r></w:p></w:body></w:document>'
    const zip = zipSync({ "word/document.xml": strToU8(doc), "[Content_Types].xml": strToU8('<?xml version="1.0"?><Types/>') })
    expect(docxText(zip).text).toContain("Lucas")
    expect(() => docxText(zipSync({ "word/document.xml": strToU8(doc.replace("</w:document>", "")) }))).toThrow("truncated")
    expect(() => docxText(zipSync({ "other.xml": strToU8("<a/>") }))).toThrow("no word/document.xml")
  })
})

describe("the running header check on a generated docx", () => {
  const h1 = (t: string) => ({ content: `<h1 class="resource-title">${t}</h1>` })
  const space = { content: '<p class="line-space"></p>' }
  const parts = [
    h1("Lucas"),
    space,
    h1("Unlocked Literal Bible"),
    { content: '<p class="ulb-chapter-num">1</p><p class="ulb-text">text</p>' },
    space,
    h1("Translation Notes"),
    { content: "<h2>Luke 1:1</h2><p>note</p>" },
    space,
    h1("Unlocked Literal Bible"),
    { content: '<p class="ulb-text">more</p>' },
  ]
  const build = (): Uint8Array => {
    const dir = mkdtempSync(join(tmpdir(), "docxcheck-"))
    writeFileSync(join(dir, "parts.json"), JSON.stringify(parts))
    execFileSync("python3", [join(here, "../python/docxgen/gen_docx.py"), join(dir, "parts.json"), join(dir, "out.docx"), "--book", "Luke"])
    return new Uint8Array(readFileSync(join(dir, "out.docx")))
  }
  it("accepts what the generator writes", () => {
    expect(runningHeaderProblems(unzipSync(build()))).toEqual([])
  })
  it("finds a header that names a resource too early", () => {
    const files = unzipSync(build())
    // swap the labels of the Unlocked Literal Bible and Translation Notes header parts
    const rewrite = (name: string, from: string, to: string): void => {
      files[name] = new TextEncoder().encode(new TextDecoder().decode(files[name]).replace(from, to))
    }
    for (const name of Object.keys(files).filter((n) => /^word\/headerL\d+\.xml$/.test(n))) {
      const xml = new TextDecoder().decode(files[name])
      if (xml.includes("Unlocked Literal Bible")) rewrite(name, "Unlocked Literal Bible", "Translation Notes")
      else if (xml.includes("Translation Notes")) rewrite(name, "Translation Notes", "Unlocked Literal Bible")
    }
    expect(runningHeaderProblems(files).length).toBeGreaterThan(0)
  })
})
