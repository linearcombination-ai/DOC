import { describe, expect, it } from "vitest"
import { ctime } from "../src/jobs/pipeline.ts"

describe("ctime (Python's datetime.now().ctime(), printed in DOC's HTML header)", () => {
  it("pads the day to two columns and the clock to two digits, local time", () => {
    expect(ctime(new Date(2026, 11, 1, 14, 3, 22).getTime())).toBe("Tue Dec  1 14:03:22 2026")
    expect(ctime(new Date(2026, 0, 31, 0, 5, 9).getTime())).toBe("Sat Jan 31 00:05:09 2026")
  })
})
