/** The fence rule alone (docs/STET-PASSAGES-SEAMS.md, section 5), enforced in CI: `npm run lint:fence`.
 * The package's full ESLint config (.eslintrc.cjs) is DOC's, and the pages copied from DOC carry DOC's own findings; those are not this check's business. */
module.exports = {
	root: true,
	parser: '@typescript-eslint/parser',
	parserOptions: { sourceType: 'module', ecmaVersion: 2020, extraFileExtensions: ['.svelte'] },
	overrides: [{ files: ['*.svelte'], parser: 'svelte-eslint-parser', parserOptions: { parser: '@typescript-eslint/parser' } }],
	plugins: ['svelte', '@typescript-eslint'],
	rules: {
		'no-restricted-imports': [
			'error',
			{
				patterns: [
					{ group: ['**/frontend/**', '../frontend/*', '../../frontend/*', '**/frontend/src/*'], message: "Passages does not import DOC's frontend; share through $kit (frontend-kit) only." },
					{ group: ['**/frontend-stet/**', '$lib/stet/*', '$lib/stet', '$lib/stores/*'], message: 'No other app and no DOC store: the Passages stores live in $lib/passages/stores.' },
					{ group: ['../frontend-kit/*', '../../frontend-kit/*', '../../../frontend-kit/*'], message: 'Use the $kit alias.' }
				]
			}
		]
	}
};
