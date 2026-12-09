// The Translation Words choice: three modes, the link to the definitions online is the default, the request carries the choice only when Translation Words is chosen, and every
// message the choice names is in the web catalog.
import { describe, expect, it } from 'vitest'
import doc from '$catalog/doc/en.json'
import { DEFAULT_TW_MODE, TW_MODE_CHOICES, twModeForRequest, type TwMode } from './twMode'

describe('tw_mode', () => {
  it('has the three values the API takes, the link first and the default', () => {
    expect(TW_MODE_CHOICES.map((c) => c.value)).toEqual(['link', 'include_used', 'include'])
    expect(DEFAULT_TW_MODE).toBe('link')
    expect(TW_MODE_CHOICES[0]?.value).toBe(DEFAULT_TW_MODE)
  })

  it('names, for each choice, a label and a help text that are in the catalog and say something', () => {
    const messages = doc as Record<string, string>
    for (const choice of TW_MODE_CHOICES) {
      for (const id of [choice.label, choice.help]) {
        expect(messages[id], id).toBeTruthy()
      }
    }
    expect(messages['doc_tw_mode_title']).toBeTruthy()
  })

  it('does not use the word never in the text of the page', () => {
    const messages = doc as Record<string, string>
    for (const [id, text] of Object.entries(messages)) {
      if (id.startsWith('doc_tw_mode_')) expect(text.toLowerCase(), id).not.toMatch(/\bnever\b/)
    }
  })

  it('does not say that the definitions are all included when no Bible text is chosen (they are the words of the chosen books whatever else is chosen)', () => {
    const messages = doc as Record<string, string>
    expect(messages['doc_tw_mode_used_help']).toMatch(/Bible text of the chosen books/i)
    expect(messages['doc_tw_mode_used_help']).not.toMatch(/no Bible text|all the definitions/i)
  })

  it('sends the choice when Translation Words is chosen and the link when it is not', () => {
    for (const mode of ['link', 'include_used', 'include'] as TwMode[]) {
      expect(twModeForRequest(true, mode)).toBe(mode)
      expect(twModeForRequest(false, mode)).toBe('link')
    }
  })
})
