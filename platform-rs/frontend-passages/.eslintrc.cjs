/** @type { import("eslint").Linter.Config } */
module.exports = {
	root: true,
	extends: [
		'eslint:recommended',
		'plugin:@typescript-eslint/recommended',
		'plugin:svelte/recommended',
		'prettier'
	],
	parser: '@typescript-eslint/parser',
	plugins: ['@typescript-eslint'],
	parserOptions: {
		sourceType: 'module',
		ecmaVersion: 2020,
		extraFileExtensions: ['.svelte']
	},
	rules: {
		// The fence (docs/STET-PASSAGES-SEAMS.md section 5): this package may not reach into DOC's frontend (its routes, its stores, its lib) nor into another app.
		// The only code shared is the kit, through the $kit alias.
		'no-restricted-imports': [
			'error',
			{
				patterns: [
					{ group: ['**/frontend/**', '../frontend/*', '../../frontend/*'], message: "Passages does not import DOC's frontend; share through $kit (frontend-kit) only." },
					{ group: ['**/frontend-stet/**', '$lib/stet/*', '$lib/stores/*'], message: 'No other app and no DOC store: the Passages stores live in $lib/passages/stores.' },
					{ group: ['../frontend-kit/*', '../../frontend-kit/*'], message: 'Use the $kit alias.' }
				]
			}
		]
	},
	env: {
		browser: true,
		es2017: true,
		node: true
	},
	overrides: [
		{
			files: ['*.svelte'],
			parser: 'svelte-eslint-parser',
			parserOptions: {
				parser: '@typescript-eslint/parser'
			}
		}
	]
};
