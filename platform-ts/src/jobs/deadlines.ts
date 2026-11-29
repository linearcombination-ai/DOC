/** Deadlines and ceilings that grow with the size of the request, so a very large request is slow but still ends in a document. */

/** 1 for a request of up to `base` resources, resources / base above that. */
export function deadlineScale(resources: number, base: number): number {
  return Math.max(1, resources / Math.max(1, base))
}

export const scaled = (ms: number, scale: number): number => Math.round(ms * scale)

/** The number of resources in a document request body (0 when it has none, which the core reports as a schema problem). */
export function resourceCount(request: Record<string, unknown>): number {
  const list = request["resource_requests"]
  return Array.isArray(list) ? list.length : 0
}
