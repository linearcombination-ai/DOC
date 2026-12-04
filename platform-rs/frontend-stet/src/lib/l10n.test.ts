// The same catalog files the Rust crate doc-l10n reads (crates/doc-l10n/tests/fixtures/sefer_style: flat JSON, snake_case ids, ICU MessageFormat), read here
// by the frontend toolchain without a change: vite imports the JSON as it is, intl-messageformat (the FormatJS library, the same family as the Rust engine)
// formats it. Sefer's own toolchain is Paraglide with the inlang ICU plugin; both read this file shape.
import { describe, expect, it } from 'vitest'
import { IntlMessageFormat } from 'intl-messageformat'
import en from '../../../crates/doc-l10n/tests/fixtures/sefer_style/en.json'
import es from '../../../crates/doc-l10n/tests/fixtures/sefer_style/es-419.json'
import real from '../../../crates/doc-l10n/catalog/en.json'
import esStates from '../../../crates/doc-l10n/tests/fixtures/sefer_style/es-419.states.json'

type Catalog = Record<string, string>

const format = (catalog: Catalog, locale: string, id: string, values: Record<string, string | number> = {}): string => {
	const text = catalog[id]
	if (text === undefined) throw new Error(`no message ${id}`)
	return String(new IntlMessageFormat(text, locale).format(values))
}

describe('the catalog files of the Rust crate, read by the frontend toolchain', () => {
	it('is flat JSON of strings with snake_case ids, and the translation has the same ids', () => {
		for (const catalog of [en, es] as Catalog[]) {
			for (const [id, text] of Object.entries(catalog)) {
				expect(id).toMatch(/^[a-z][a-z0-9]*(_[a-z0-9]+)+$/)
				expect(typeof text).toBe('string')
			}
		}
		expect(Object.keys(es)).toEqual(Object.keys(en))
	})

	it('fills a whole sentence', () => {
		const values = { language: 'French', own_name: 'Français', resources: 'Unlocked Literal Bible, Translation Notes', books: 'Mark' }
		expect(format(en, 'en', 'doc_title_page_line', values)).toBe('French (Français): Unlocked Literal Bible, Translation Notes for Mark')
		expect(format(es, 'es-419', 'doc_title_page_line', values)).toBe('French (Français): Unlocked Literal Bible, Translation Notes para Mark')
	})

	it('chooses the plural form by the language', () => {
		expect(format(en, 'en', 'doc_book_count', { count: 1 })).toBe('1 book selected')
		expect(format(en, 'en', 'doc_book_count', { count: 66 })).toBe('66 books selected')
		expect(format(es, 'es-419', 'doc_book_count', { count: 1 })).toBe('1 libro seleccionados')
		const ru = '{n, plural, one {# книга} few {# книги} many {# книг} other {# книги}}'
		const inRussian = (n: number) => String(new IntlMessageFormat(ru, 'ru').format({ n }))
		expect([1, 2, 5, 21].map(inRussian)).toEqual(['1 книга', '2 книги', '5 книг', '21 книга'])
	})

	it('chooses by select, with other as the default', () => {
		expect(format(en, 'en', 'doc_testament_phrase', { testament: 'ot', books: '' })).toBe('Old Testament')
		expect(format(en, 'en', 'doc_testament_phrase', { testament: 'x', books: 'Genesis, Jude' })).toBe('Genesis, Jude')
		expect(format(es, 'es-419', 'doc_testament_phrase', { testament: 'nt', books: '' })).toBe('Nuevo Testamento')
	})

	it('takes a list as a placeholder, formatted by the platform in the language\'s own pattern', () => {
		const items = new Intl.ListFormat('es-419', { type: 'conjunction' }).format(['a', 'b', 'c'])
		expect(format(es, 'es-419', 'doc_resources_list', { resources: items })).toBe('Recursos: a, b y c')
		expect(new Intl.ListFormat('en', { type: 'conjunction' }).format(['Genesis', 'Exodus', 'Jude'])).toBe('Genesis, Exodus, and Jude')
	})

	it('reads quoted braces the way the Rust side does', () => {
		expect(format(en, 'en', 'doc_quoted_brace')).toBe("Use {braces} like this; it's fine")
	})

	it('has a states file with the shape the Rust side reads (state, and the hash of the English text it translated)', () => {
		for (const [id, entry] of Object.entries(esStates as Record<string, { state: string; en: string }>)) {
			expect(Object.keys(en)).toContain(id)
			expect(['draft', 'proposed', 'approved']).toContain(entry.state)
			expect(entry.en).toMatch(/^[0-9a-f]{8}$/)
		}
	})

	it('reads every message of the real English catalog, and fills the title line the way the Rust side does', () => {
		const catalog = real as Catalog
		expect(Object.keys(catalog).length).toBeGreaterThan(40)
		for (const [id, text] of Object.entries(catalog)) {
			const names = [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1])
			const values = Object.fromEntries(names.map((n) => [n, 'x']))
			expect(() => new IntlMessageFormat(text, 'en').format(values), id).not.toThrow()
		}
		const title = format(catalog, 'en', 'doc_title_page_line', { language: 'French', own_name: 'Fran\u00e7ais', resources: 'Unlocked Literal Bible', books: 'Mark' })
		expect(title).toBe('French (Fran\u00e7ais): Unlocked Literal Bible for Mark')
		expect(format(catalog, 'en', 'doc_page_footer', { page: '1', pages: '2' })).toBe('Page 1 of 2')
		expect(format(catalog, 'en', 'doc_resource_name_rg')).toBe("NT Survey Reviewers' Guide")
		expect(format(catalog, 'en', 'doc_resource_name_ugnt')).toBe('unfoldingWord\u00ae Greek New Testament')
	})
})
