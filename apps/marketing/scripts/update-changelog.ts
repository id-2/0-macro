/**
 * Updates the public changelog from merged pull requests and the live app.
 *
 *   bun run changelog
 *   bun run changelog --preview <commit> --out /tmp/changelog.json
 *
 * The preview shows the page as if the commit were already live. It never
 * touches the published file. Rules: README.md, "Changelog".
 */
import fs from 'node:fs';
import path from 'node:path';
import { parseArgs } from 'node:util';
import type { Changelog } from '../src/features/changelog/core/changelog';
import { buildChangelog, type LiveBuild } from './changelog/build';
import {
  httpJson,
  moscowDay,
  readLiveBuild,
  readLiveManifest,
  readMergedPulls,
} from './changelog/github';
import { parseNotesFile } from './changelog/notes';

const root = path.resolve(import.meta.dirname, '..');
const PUBLISHED = path.join(root, 'src/features/changelog/data/changelog.json');
const NOTES = path.join(root, 'changelog/notes.md');
const LIVE_MANIFEST = 'https://app.rox.one/app/bundle-manifest.json';

const { values: options } = parseArgs({
  options: { preview: { type: 'string' }, out: { type: 'string' } },
});
if (Boolean(options.preview) !== Boolean(options.out))
  throw new Error('--preview and --out go together');
const target = options.out ? path.resolve(options.out) : PUBLISHED;
if (options.preview && target === PUBLISHED)
  throw new Error('A preview must not overwrite the published changelog');

const fetchJson = httpJson(process.env.GITHUB_TOKEN);
const previous = JSON.parse(fs.readFileSync(PUBLISHED, 'utf8')) as Changelog;
const notes = parseNotesFile(fs.readFileSync(NOTES, 'utf8'));

async function findLiveBuild(): Promise<LiveBuild | undefined> {
  const release = options.preview
    ? { sha: options.preview, date: moscowDay(Date.now()) }
    : await readLiveManifest(fetchJson, LIVE_MANIFEST);
  if ('label' in release) {
    console.warn(
      `The live app reports "${release.label}", not a commit. No release was added or removed; texts were refreshed.`
    );
    return undefined;
  }
  return readLiveBuild(fetchJson, previous.repository, previous.since, release);
}

const live = await findLiveBuild();
const pulls = await readMergedPulls(fetchJson, previous.repository);
const { changelog, report } = buildChangelog({ previous, pulls, notes, live });

const list = (numbers: number[]) =>
  numbers.length ? numbers.map((number) => `#${number}`).join(', ') : 'none';
console.log(`New in the changelog: ${list(report.added)}`);
console.log(`No longer live, removed: ${list(report.withdrawn)}`);
console.log(
  `${live ? 'Merged, not live yet' : 'Merged, unknown whether live'}: ${list(report.waiting)}`
);
console.log(`Held, needs a reviewed note: ${list(report.held)}`);
console.log(`Taken back by a later change: ${list(report.cancelled)}`);
console.log(`Live without a note: ${list(report.missing)}`);
for (const { pull, line } of report.malformed)
  console.warn(
    `#${pull}: not listed, this line does not follow the format: ${line}`
  );

const output = `${JSON.stringify(changelog, null, 2)}\n`;
const current = fs.existsSync(target) ? fs.readFileSync(target, 'utf8') : '';
if (output === current) {
  console.log('Nothing changed.');
} else {
  fs.writeFileSync(target, output);
  console.log(`Wrote ${path.relative(process.cwd(), target)}`);
}
