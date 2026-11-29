import { describe, expect, it } from "vitest"
import { deadlineScale, resourceCount, scaled } from "../src/jobs/deadlines.ts"

describe("deadlines that grow with the request", () => {
  it("leaves a request of up to the base size alone", () => {
    expect(deadlineScale(0, 20)).toBe(1)
    expect(deadlineScale(20, 20)).toBe(1)
    expect(scaled(120_000, deadlineScale(7, 20))).toBe(120_000)
  })
  it("scales a larger request in proportion: the whole Bible, two languages, nine resource types", () => {
    expect(deadlineScale(594, 20)).toBeCloseTo(29.7, 5)
    expect(scaled(120_000, deadlineScale(594, 20))).toBe(3_564_000)
  })
  it("never divides by zero or shrinks", () => {
    expect(deadlineScale(5, 0)).toBe(5)
    expect(deadlineScale(1, 1000)).toBe(1)
  })
  it("counts the resources of a request body", () => {
    expect(resourceCount({ resource_requests: [{}, {}, {}] })).toBe(3)
    expect(resourceCount({ resource_requests: "no" })).toBe(0)
    expect(resourceCount({})).toBe(0)
  })
})
