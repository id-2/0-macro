import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { PANEL_ICON_FILES } from '../../../web/scripts/generate-extension-entries';
import { appName } from '../../../web/src/features/extensions/core/bots';
import type { CatalogSources } from './build';

const EXTENSIONS = path.resolve(import.meta.dirname, '../../../../extensions');
const { resolve } = createRequire(import.meta.url);

// The table of the app covers panels; bots are the only packages without one.
const ICON_FILES: Readonly<Record<string, string>> = {
  ...PANEL_ICON_FILES,
  robot: 'robot',
};

const readJson = (file: string) =>
  JSON.parse(fs.readFileSync(path.join(EXTENSIONS, file), 'utf8'));

/** The icon the app shows for the same name, as one SVG path. */
function readIcon(name: string): string | undefined {
  if (!Object.hasOwn(ICON_FILES, name)) return undefined;
  const file = resolve(`@phosphor-icons/core/regular/${ICON_FILES[name]}.svg`);
  const svg = fs.readFileSync(file, 'utf8');
  return /^<svg [^>]*viewBox="0 0 256 256"[^>]*><path d="([^"]+)"\/><\/svg>\s*$/.exec(
    svg
  )?.[1];
}

function readBotServices(id: string): string[] | undefined {
  const file = `catalog/bots/${id}/rox-extension.json`;
  if (!fs.existsSync(path.join(EXTENSIONS, file))) return undefined;
  return (readJson(file).botTemplate.connections ?? []).map(appName);
}

/** Reads the signed list of packages of this repository. */
export const readCatalogSources = (): CatalogSources => ({
  packages: readJson('index/index.json').packages,
  revocations: readJson('index/revocations.json').entries,
  locales: fs
    .readdirSync(path.join(EXTENSIONS, 'locales/ru'))
    .filter((file) => file.endsWith('.json'))
    .sort()
    .map((file) => readJson(`locales/ru/${file}`)),
  botServices: readBotServices,
  icon: readIcon,
});
