// The resource types page: a name is shown in the page's language by the code, the logic reads the code and never the name, and a name with a comma is whole.
import { describe, expect, it } from 'vitest'
import doc from '$catalog/doc/en.json'
import {
  RESOURCE_TYPE_IDS,
  enforceNotesExclusivity,
  joinResourceType,
  resourceTypeDisplayName,
  resourceTypeText,
  splitResourceType,
  type ResourceTypeId
} from './resourceTypes'

// the page language Chinese: the drafts of `doc_resource_type_*` (a machine draft); Urdu likewise
const ZH: Record<string, string> = {
  doc_resource_type_tn: '翻译注释',
  doc_resource_type_tn_condensed: '精简版翻译注释',
  doc_resource_type_tq: '翻译问题',
  doc_resource_type_tw: '翻译词汇',
  doc_resource_type_ulb: '开放直译版圣经'
}
const UR: Record<string, string> = {
  doc_resource_type_tn: 'ترجمے کے نوٹس',
  doc_resource_type_tn_condensed: 'مختصر ترجمے کے نوٹس'
}
const english = doc as Record<string, string>
// a catalog lookup as the page does it: the language's message, else the English one
const tIn = (messages: Record<string, string>) => (id: ResourceTypeId) =>
  messages[id] ?? english[id]

describe('the name of a resource type from its code', () => {
  it('is the English catalog text for English, which is the name the server gives', () => {
    expect(resourceTypeText('tn', 'Translation Notes', tIn({}))).toBe('Translation Notes')
    expect(resourceTypeText('tn-condensed', 'Condensed Translation Notes', tIn({}))).toBe(
      'Condensed Translation Notes'
    )
    expect(resourceTypeText('ulb', 'Unlocked Literal Bible', tIn({}))).toBe(
      'Unlocked Literal Bible'
    )
    for (const [code, id] of Object.entries(RESOURCE_TYPE_IDS))
      expect(english[id], `${code}: ${id} is in the English catalog`).toBeTruthy()
  })

  it('is the message of the page language when the language has one', () => {
    expect(resourceTypeText('tn', 'Translation Notes', tIn(ZH))).toBe('翻译注释')
    expect(resourceTypeText('tq', 'Translation Questions', tIn(ZH))).toBe('翻译问题')
    expect(resourceTypeText('tn-condensed', 'Condensed Translation Notes', tIn(UR))).toBe(
      'مختصر ترجمے کے نوٹس'
    )
  })

  it('falls back to the English name for a language that has no message for the code', () => {
    expect(resourceTypeText('tw', 'Translation Words', tIn(UR))).toBe('Translation Words')
  })

  it('keeps a Bible with a title of its own, and a code it does not know, as the server gives them, in every language', () => {
    for (const messages of [{}, ZH, UR]) {
      expect(resourceTypeText('cuv', '新标点和合本', tIn(messages))).toBe('新标点和合本')
      expect(resourceTypeText('f10', 'French Louis Segond 1910 Bible', tIn(messages))).toBe(
        'French Louis Segond 1910 Bible'
      )
      expect(resourceTypeText('udb', 'Unlocked Dynamic Bible', tIn(messages))).toBe(
        'Unlocked Dynamic Bible'
      )
    }
    expect(resourceTypeText('zzz', undefined, tIn(ZH))).toBe('zzz')
  })

  it('is read from an entry of the basket', () => {
    expect(resourceTypeDisplayName('zh, tn, Translation Notes', tIn(ZH))).toBe('翻译注释')
    expect(resourceTypeDisplayName('zh, cuv, 新标点和合本', tIn(ZH))).toBe('新标点和合本')
    expect(resourceTypeDisplayName('en, tn, Translation Notes', tIn({}))).toBe('Translation Notes')
  })
})

describe('an entry of the basket, <language>, <code>, <name>', () => {
  it('splits into the three fields, and joins back', () => {
    expect(splitResourceType('zh, tn, Translation Notes')).toEqual([
      'zh',
      'tn',
      'Translation Notes'
    ])
    expect(joinResourceType('zh', 'tn', 'Translation Notes')).toBe('zh, tn, Translation Notes')
  })

  it('keeps a name that has a comma in it whole', () => {
    expect(splitResourceType('fr, tn, Notes de traduction, version complète')).toEqual([
      'fr',
      'tn',
      'Notes de traduction, version complète'
    ])
    expect(splitResourceType(joinResourceType('xx', 'tq', 'a, b, c'))).toEqual([
      'xx',
      'tq',
      'a, b, c'
    ])
  })

  it('has undefined for a field that is not there', () => {
    expect(splitResourceType('zh, tn')).toEqual(['zh', 'tn', undefined])
    expect(splitResourceType('zh')).toEqual(['zh', undefined, undefined])
    expect(splitResourceType(undefined)).toEqual([undefined, undefined, undefined])
  })
})

describe('Translation Notes and Condensed Translation Notes exclude each other, by code', () => {
  // the names are the Chinese ones, and the Urdu one for a second language: nothing here is the English "Translation Notes"
  const tn = 'zh, tn, 翻译注释'
  const ctn = 'zh, tn-condensed, 精简版翻译注释'
  const tq = 'zh, tq, 翻译问题'
  const urTn = 'ur-deva, tn, ترجمے کے نوٹس'
  const urCtn = 'ur-deva, tn-condensed, مختصر ترجمے کے نوٹس'

  it('removes the standard notes when the condensed ones were just checked', () => {
    expect(enforceNotesExclusivity([tn, ctn], [tn])).toEqual({ items: [ctn], changed: true })
  })

  it('removes the condensed notes when the standard notes were just checked', () => {
    expect(enforceNotesExclusivity([ctn, tn], [ctn])).toEqual({ items: [tn], changed: true })
  })

  it('removes the condensed notes when the state is ambiguous (both are new)', () => {
    expect(enforceNotesExclusivity([tn, ctn, tq], [])).toEqual({ items: [tn, tq], changed: true })
  })

  it('leaves a selection with one of them, or neither, alone', () => {
    expect(enforceNotesExclusivity([tn, tq], [tn])).toEqual({ items: [tn, tq], changed: false })
    expect(enforceNotesExclusivity([ctn], [])).toEqual({ items: [ctn], changed: false })
    expect(enforceNotesExclusivity([tq], [])).toEqual({ items: [tq], changed: false })
  })

  it('works per language: the notes of one language do not remove those of another', () => {
    expect(enforceNotesExclusivity([tn, urCtn], [tn])).toEqual({
      items: [tn, urCtn],
      changed: false
    })
    expect(enforceNotesExclusivity([tn, urTn, urCtn], [tn, urTn])).toEqual({
      items: [tn, urCtn],
      changed: true
    })
  })

  it('does not look at the name: a name that is English for another code decides nothing', () => {
    // a `tn` entry that carries the English name of the condensed notes is still `tn` (the condensed ones were just added, so it goes); the other way round likewise
    expect(
      enforceNotesExclusivity(
        ['zh, tn, Condensed Translation Notes', ctn],
        ['zh, tn, Condensed Translation Notes']
      )
    ).toEqual({ items: [ctn], changed: true })
    expect(
      enforceNotesExclusivity(
        [tn, 'zh, tn-condensed, Translation Notes'],
        ['zh, tn-condensed, Translation Notes']
      )
    ).toEqual({ items: [tn], changed: true })
  })
})
