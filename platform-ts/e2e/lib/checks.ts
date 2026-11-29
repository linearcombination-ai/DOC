/**
 * The check helpers of DOC's tests/shared/utils.py, ported one to one. Pure functions on text, so they are unit-tested without a stack.
 * Each throws an Error whose message says what was wrong; returning means the check passed.
 */

/** `re.search(r"<body.*?>(.*?)</body>", html, re.DOTALL)` group 1. */
export function bodyOf(html: string): string | null {
  const m = /<body.*?>(.*?)<\/body>/s.exec(html)
  return m ? (m[1] ?? "") : null
}

/** check_finished_document_with_verses_success: the body has verse markers. */
export function checkWithVerses(html: string): void {
  const body = bodyOf(html)
  if (body === null) throw new Error("Body not found in HTML")
  if (!body.includes('class="versemarker"')) throw new Error("No verses found in HTML")
}

/** check_finished_document_without_verses_success: the body has no `class="verse"`. */
export function checkWithoutVerses(html: string): void {
  const body = bodyOf(html)
  if (body === null) throw new Error("Body not found in HTML")
  if (body.includes('class="verse"')) throw new Error('Found class="verse" in the body')
}

/** check_finished_document_with_body_success: `<body>` holds something other than white space. */
export function checkWithBody(html: string): void {
  if (!/<body.*?>(\s*\S.*\S\s*|\s*\S\s*)<\/body>/s.test(html)) throw new Error("Body not found in HTML")
}

/** is_within_distance: both phrases occur and their first occurrences are at most `distance` characters apart. */
export function isWithinDistance(text: string, a: string, b: string, distance: number): boolean {
  const i = text.indexOf(a)
  const j = text.indexOf(b)
  if (i === -1 || j === -1) return false
  return Math.abs(i - j) <= distance
}

export type CheckKind = "verses" | "without_verses" | "body" | "result"

/** Run the check of that kind on the finished HTML (`result` only needs the file to exist, which the caller has already proved). */
export function runHtmlCheck(kind: CheckKind, html: string): void {
  if (kind === "verses") checkWithVerses(html)
  else if (kind === "without_verses") checkWithoutVerses(html)
  else if (kind === "body") checkWithBody(html)
}
