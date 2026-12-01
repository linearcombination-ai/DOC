import { zipSync, strToU8 } from "fflate"
import { describe, expect, it } from "vitest"
import { diffParts, zipParts } from "../src/jobs/zipparts.ts"

const zip = (files: Record<string, string>, level: 0 | 6 = 6): Uint8Array =>
  zipSync(Object.fromEntries(Object.entries(files).map(([k, v]) => [k, [strToU8(v), { level }] as [Uint8Array, { level: 0 | 6 }]])))

describe("zipparts", () => {
  it("reads deflated and stored entries in archive order", () => {
    const parts = zipParts(zip({ "b.xml": "<b>".repeat(500), "a.xml": "<a/>" }))
    expect(parts.map((p) => p.name)).toEqual(["b.xml", "a.xml"])
    expect(parts[0]?.data.toString()).toBe("<b>".repeat(500))
    expect(zipParts(zip({ "s.txt": "stored" }, 0))[0]?.data.toString()).toBe("stored")
  })

  it("is not fooled by compression: equal parts compressed differently are no difference", () => {
    expect(diffParts(zipParts(zip({ "x.xml": "same ".repeat(100) }, 0)), zipParts(zip({ "x.xml": "same ".repeat(100) }, 6)))).toEqual([])
  })

  it("reports a differing byte with context, a missing part and an extra part", () => {
    const d = diffParts(zipParts(zip({ "x.xml": "hello world", "only-a": "1" })), zipParts(zip({ "x.xml": "hello wurld", "only-b": "2" })))
    expect(d).toContainEqual(expect.objectContaining({ part: "x.xml", kind: "bytes", firstDifference: 7 }))
    expect(d).toContainEqual(expect.objectContaining({ part: "only-a", kind: "only_a" }))
    expect(d).toContainEqual(expect.objectContaining({ part: "only-b", kind: "only_b" }))
  })

  it("rejects what is not a zip", () => {
    expect(() => zipParts(Buffer.from("not a zip at all, just text, long enough to hold a record"))).toThrow(/not a zip/)
  })
})
