// Writes crates/doc-l10n/tests/fixtures/plural_categories.json: the browser's plural category (Intl.PluralRules, cardinal) of every integer 0..200 for each
// language of the gateway set (catalog/gateway_flags.json plus `members_added` of catalog/gateway_aliases.json; `en` is kept: the source). The Rust test `tests/plurals.rs` compares ICU4X (what the Rust
// side formats with) against this table. Node's ICU data is the browser's stand-in.
//
// A language the engine has no plural data for is not guessed: `resolved` says which locale Intl really used; when it is not the asked one the row is marked
// `unsupported` and carries `other` for every number (ilo and pmy: the policy of the round is `other` only, which is what ICU4X's root rules give them too).
//
// usage: node ci/gen_plural_table.mjs [--check]     (--check: fail when the committed table differs from this Node; a manual check, not a CI step, because a Node with newer CLDR changes the table and the difference has to be read)
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
// the set: the API's flags plus the languages added by hand (`members_added` of gateway_aliases.json: nl)
const catalog = join(here, '../crates/doc-l10n/catalog');
const flags = {
  ...JSON.parse(readFileSync(join(catalog, 'gateway_flags.json'), 'utf8')).flags,
  ...JSON.parse(readFileSync(join(catalog, 'gateway_aliases.json'), 'utf8')).members_added,
};
const out = join(here, '../crates/doc-l10n/tests/fixtures/plural_categories.json');
const CODE = { zero: 'z', one: 'o', two: 't', few: 'f', many: 'm', other: 'x' };
const LIMIT = 200;

const rows = {};
for (const lang of Object.keys(flags).sort()) {
  const pr = new Intl.PluralRules(lang, { type: 'cardinal' });
  const resolved = pr.resolvedOptions().locale;
  const supported = Intl.PluralRules.supportedLocalesOf([lang]).length > 0;
  let cats = '';
  for (let n = 0; n <= LIMIT; n++) cats += supported ? CODE[pr.select(n)] : 'x';
  rows[lang] = { resolved, ...(supported ? {} : { unsupported: true }), categories: cats };
}
const doc = {
  _note: 'Written by platform-rs/ci/gen_plural_table.mjs. Per language: the cardinal plural category of 0..200 as one letter each (z zero, o one, t two, f few, m many, x other). `unsupported`: Node has no plural data for the tag; the row is `other` only.',
  node: process.versions.node,
  icu: process.versions.icu,
  limit: LIMIT,
  languages: rows,
};
const text = JSON.stringify(doc, null, 1) + '\n';
if (process.argv.includes('--check')) {
  const have = JSON.parse(readFileSync(out, 'utf8'));
  // the Node and ICU versions may differ between machines; the table itself must not
  if (JSON.stringify(have.languages) !== JSON.stringify(rows)) {
    console.error('plural_categories.json differs from this Node: regenerate with node ci/gen_plural_table.mjs and review the diff');
    process.exit(1);
  }
  console.log(`plural table matches (${Object.keys(rows).length} languages)`);
} else {
  writeFileSync(out, text);
  console.log(`wrote ${out}`);
}
