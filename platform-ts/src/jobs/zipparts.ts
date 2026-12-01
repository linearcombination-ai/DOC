/** Read the parts of a zip archive (the central directory, stored or deflated entries) and compare two archives part by part: the docx engines' differential check. */
import { inflateRawSync } from "node:zlib"

export interface ZipPart {
  name: string
  data: Buffer
}

const EOCD = 0x06054b50
const CENTRAL = 0x02014b50
const LOCAL = 0x04034b50

export function zipParts(bytes: Uint8Array): ZipPart[] {
  const buf = Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  let eocd = -1
  for (let i = buf.length - 22; i >= Math.max(0, buf.length - 22 - 65_535); i -= 1) {
    if (buf.readUInt32LE(i) === EOCD) {
      eocd = i
      break
    }
  }
  if (eocd < 0) throw new Error("not a zip archive: no end-of-central-directory record")
  const count = buf.readUInt16LE(eocd + 10)
  let at = buf.readUInt32LE(eocd + 16)
  const parts: ZipPart[] = []
  for (let n = 0; n < count; n += 1) {
    if (buf.readUInt32LE(at) !== CENTRAL) throw new Error("zip: bad central directory entry")
    const method = buf.readUInt16LE(at + 10)
    const compressed = buf.readUInt32LE(at + 20)
    const nameLength = buf.readUInt16LE(at + 28)
    const extraLength = buf.readUInt16LE(at + 30)
    const commentLength = buf.readUInt16LE(at + 32)
    const local = buf.readUInt32LE(at + 42)
    const name = buf.toString("utf8", at + 46, at + 46 + nameLength)
    if (buf.readUInt32LE(local) !== LOCAL) throw new Error(`zip: bad local header for ${name}`)
    const start = local + 30 + buf.readUInt16LE(local + 26) + buf.readUInt16LE(local + 28)
    const raw = buf.subarray(start, start + compressed)
    if (method !== 0 && method !== 8) throw new Error(`zip: ${name} uses compression method ${method}`)
    parts.push({ name, data: method === 0 ? Buffer.from(raw) : inflateRawSync(raw) })
    at += 46 + nameLength + extraLength + commentLength
  }
  return parts
}

export interface PartDifference {
  part: string
  /** `only_a`, `only_b` (a part one archive lacks), `order` (same parts, different order) or `bytes`. */
  kind: "only_a" | "only_b" | "order" | "bytes"
  aBytes?: number
  bBytes?: number
  firstDifference?: number
  a?: string
  b?: string
}

/** Every difference between two archives' parts: missing parts, a different order, and for equal names the first differing byte with a little context. */
export function diffParts(a: readonly ZipPart[], b: readonly ZipPart[]): PartDifference[] {
  const out: PartDifference[] = []
  const bByName = new Map(b.map((p) => [p.name, p]))
  const aNames = new Set(a.map((p) => p.name))
  for (const p of a) {
    const q = bByName.get(p.name)
    if (!q) {
      out.push({ part: p.name, kind: "only_a", aBytes: p.data.length })
      continue
    }
    if (p.data.equals(q.data)) continue
    let at = 0
    while (at < p.data.length && at < q.data.length && p.data[at] === q.data[at]) at += 1
    const from = Math.max(0, at - 60)
    out.push({
      part: p.name,
      kind: "bytes",
      aBytes: p.data.length,
      bBytes: q.data.length,
      firstDifference: at,
      a: p.data.toString("utf8", from, Math.min(p.data.length, at + 140)),
      b: q.data.toString("utf8", from, Math.min(q.data.length, at + 140)),
    })
  }
  for (const q of b) if (!aNames.has(q.name)) out.push({ part: q.name, kind: "only_b", bBytes: q.data.length })
  if (out.length === 0 && a.some((p, i) => p.name !== b[i]?.name)) out.push({ part: "(all)", kind: "order" })
  return out
}
