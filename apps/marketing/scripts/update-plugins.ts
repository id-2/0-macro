/**
 * Updates the data of the public catalog from the signed list of packages.
 *
 *   bun run plugins
 *
 * Rules: README.md, "Plugins".
 */
import fs from 'node:fs';
import path from 'node:path';
import { buildCatalog } from './plugins/build';
import { readCatalogSources } from './plugins/sources';

const target = path.resolve(
  import.meta.dirname,
  '../src/features/plugins/data/catalog.json'
);
const catalog = buildCatalog(readCatalogSources());
fs.mkdirSync(path.dirname(target), { recursive: true });
fs.writeFileSync(target, `${JSON.stringify(catalog, null, 2)}\n`);
console.log(`${catalog.packages.length} packages in ${target}`);
