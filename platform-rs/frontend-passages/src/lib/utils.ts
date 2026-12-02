import { env } from '$env/dynamic/public'
import { PUBLIC_LANG_CODES_NAMES_URL } from '$env/static/public'

// The helpers of DOC's lib/utils.ts that the Passages pages use, with the same bodies (DOC's file also carries DOC's store resets, which Passages does not use).

export function getName(codeAndName: string): string {
  return codeAndName?.split(/, (.*)/s)[1]
}
export function getCode(codeAndName: string): string {
  return codeAndName?.split(/, (.*)/s)[0]
}

export function handleError(err: unknown): string | null {
  if (typeof err === 'string') {
    return err
  }
  if (err instanceof Error) {
    return err.message
  }
  return null
}

export async function getLangCodesNames(
  apiRootUrl: string = env.PUBLIC_BACKEND_API_URL,
  langCodesAndNamesUrl: string = <string>PUBLIC_LANG_CODES_NAMES_URL
): Promise<Array<[string, string, boolean]>> {
  const response = await fetch(`${apiRootUrl}${langCodesAndNamesUrl}`)
  if (!response.ok) {
    console.log(`Error: ${response.statusText}`)
    throw new Error(response.statusText)
  }
  return await response.json()
}

export async function loadLangCodesNames(): Promise<
  [Array<[string, string, boolean]>, Array<string>, Array<string>]
> {
  const langCodeNameAndTypes = await getLangCodesNames()
  const gatewayCodesAndNames = langCodeNameAndTypes
    .filter(([, , isGateway]) => isGateway)
    .map(([code, name]) => `${code}, ${name}`)
  const heartCodesAndNames = langCodeNameAndTypes
    .filter(([, , isGateway]) => !isGateway)
    .map(([code, name]) => `${code}, ${name}`)
  return [langCodeNameAndTypes, gatewayCodesAndNames, heartCodesAndNames]
}
