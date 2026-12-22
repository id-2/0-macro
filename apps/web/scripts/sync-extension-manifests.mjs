#!/usr/bin/env node
/**
 * Syncs every curated catalog package manifest verbatim from
 * `apps/web/src/extensions/<pkg>/rox-extension.json` into
 * `extensions/<pkg>/rox-extension.json` so Docker builds that copy
 * `extensions/` carry the current manifest for every catalog package.
 *
 * Keeps `rox.control-package` intact if present.
 *
 * Usage:
 *   node apps/web/scripts/sync-extension-manifests.mjs
 *   node apps/web/scripts/sync-extension-manifests.mjs --check
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const args = process.argv.slice(2);
const unknownArgs = args.filter((arg) => arg !== '--check');
if (unknownArgs.length > 0) {
  process.stderr.write(`Unknown argument(s): ${unknownArgs.join(', ')}\n`);
  process.exit(2);
}
const checkOnly = args.includes('--check');

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, '../../..');
const extensionsRoot = path.join(repoRoot, 'extensions');
const webExtensionsRoot = path.join(repoRoot, 'apps/web/src/extensions');
const indexPath = path.join(extensionsRoot, 'index/index.json');
const listingsDir = path.join(extensionsRoot, 'catalog/listings');

const indexDoc = JSON.parse(fs.readFileSync(indexPath, 'utf8'));
const indexIds = [
  ...new Set(indexDoc.packages.map((pkg) => pkg.id)),
].sort();

const listingIds = fs
  .readdirSync(listingsDir)
  .filter((name) => name.endsWith('.json'))
  .map((name) => name.slice(0, -'.json'.length))
  .sort();

const missingInListings = indexIds.filter((id) => !listingIds.includes(id));
const extraInListings = listingIds.filter((id) => !indexIds.includes(id));
if (missingInListings.length > 0 || extraInListings.length > 0) {
  process.stderr.write(
    `Catalog mismatch between index.json and catalog/listings: missing=${JSON.stringify(missingInListings)} extra=${JSON.stringify(extraInListings)}\n`
  );
  process.exit(1);
}

const missingSource = [];
const drifted = [];
let synced = 0;
let unchanged = 0;
let botTemplates = 0;

for (const packageId of indexIds) {
  if (packageId.startsWith('rox.bots.')) {
    const botPath = path.join(
      extensionsRoot,
      'catalog/bots',
      packageId,
      'rox-extension.json'
    );
    if (!fs.existsSync(botPath)) {
      missingSource.push(packageId);
    } else {
      botTemplates += 1;
    }
    continue;
  }
  const srcPath = path.join(webExtensionsRoot, packageId, 'rox-extension.json');
  const dstPath = path.join(extensionsRoot, packageId, 'rox-extension.json');

  if (!fs.existsSync(srcPath)) {
    missingSource.push(packageId);
    continue;
  }

  const srcBytes = fs.readFileSync(srcPath);
  const dstExists = fs.existsSync(dstPath);
  const dstMatches = dstExists && fs.readFileSync(dstPath).equals(srcBytes);

  if (dstMatches) {
    unchanged += 1;
    continue;
  }

  if (checkOnly) {
    drifted.push(`${packageId} (${dstExists ? 'out-of-date' : 'missing'})`);
    continue;
  }

  fs.mkdirSync(path.dirname(dstPath), { recursive: true });
  fs.writeFileSync(dstPath, srcBytes);
  synced += 1;
}

if (missingSource.length > 0) {
  process.stderr.write(
    `Missing source manifests under apps/web/src/extensions (or extensions/catalog/bots): ${missingSource.join(', ')}\n`
  );
  process.exit(1);
}

if (checkOnly) {
  if (drifted.length > 0) {
    process.stderr.write(
      `Extension manifests out of sync (${drifted.length}/${indexIds.length}):\n`
    );
    for (const item of drifted) {
      process.stderr.write(`  - ${item}\n`);
    }
    process.exit(1);
  }
  process.stdout.write(
    `OK: ${indexIds.length} catalog manifests in sync (${unchanged} unchanged, ${botTemplates} bot templates).\n`
  );
} else {
  process.stdout.write(
    `Synced ${synced} manifest(s); ${unchanged} already up to date, ${botTemplates} bot templates (${indexIds.length} total).\n`
  );
}
