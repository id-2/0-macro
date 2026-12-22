// Writes the extension host's generated tables from the bundled manifests:
//   src/lib/extension-host/entries.generated.ts    one literal import() per release
//   src/lib/extension-host/manifests.generated.ts  contribution data per release
//   src/lib/extension-host/rail-icons.generated.ts icon of every rail panel
//
// Layout: the current release of a package lives in src/extensions/<id>/,
// the previous one (rollback target) in src/extensions/<id>/previous/. Each
// directory holds rox-extension.json and index.ts. A build carries at most
// these two releases. Full manifest validation belongs to the Rust crate
// `extension_manifest`; this script checks only what the table depends on.
//
// Usage: bun scripts/generate-extension-entries.ts [--check]
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

// Must equal HOST_MANIFEST_FIELDS in src/lib/extension-host/core/types.ts
// (the test checks it). Kept here so the script runs without the app aliases.
export const HOST_FIELDS = [
  'manifestVersion',
  'id',
  'publisher',
  'version',
  'display',
  'listing',
  'compatibility',
  'platforms',
  'locales',
  'activation',
  'parts',
  'contributions',
  'permissions',
  'dependencies',
  'settings',
  'license',
  'source',
  'limits',
] as const;

const ID_PATTERN = /^[a-z][a-z0-9-]{0,30}[a-z0-9](\.[a-z][a-z0-9-]{0,30}[a-z0-9]){1,2}$/;

// The icon a manifest `icon` name shows, as a file of @icon/system/regular.
// Keys must equal ICON_NAMES in crates/extensions/extension_manifest/src/validate.rs
// (the test checks it); an unknown name fails generation.
export const PANEL_ICON_FILES: Readonly<Record<string, string>> = {
  activity: 'pulse',
  archive: 'archive',
  'arrow-right-left': 'arrows-left-right',
  bookmark: 'flag',
  brain: 'brain',
  bug: 'bug',
  calendar: 'calendar',
  check: 'check',
  'check-square': 'check-square',
  code: 'code',
  coins: 'currency-dollar',
  'columns-2': 'columns',
  eye: 'eye',
  'eye-off': 'eye-slash',
  'file-code': 'file-code',
  'file-text': 'file-text',
  'flask-conical': 'flask',
  folder: 'folder',
  'folder-tree': 'tree-structure',
  gauge: 'gauge',
  'git-branch': 'git-branch',
  'git-diff': 'git-diff',
  'git-fork': 'git-fork',
  'git-merge': 'git-merge',
  'git-pull-request': 'git-pull-request',
  globe: 'globe',
  hand: 'hand',
  kanban: 'kanban',
  languages: 'text-aa',
  layers: 'stack',
  link: 'link',
  'list-tree': 'list',
  'message-square': 'chat-text',
  mic: 'microphone',
  monitor: 'desktop',
  'package-search': 'magnifying-glass',
  palette: 'palette',
  pin: 'push-pin',
  plug: 'plug',
  repeat: 'repeat',
  'rotate-ccw': 'arrow-counter-clockwise',
  search: 'magnifying-glass',
  server: 'hard-drives',
  'shield-check': 'shield-check',
  'shield-off': 'prohibit',
  sparkles: 'sparkle',
  table: 'table',
  terminal: 'terminal',
  upload: 'upload',
  'user-plus': 'user-plus',
  users: 'users',
  video: 'video-camera',
  'volume-2': 'speaker-high',
};

/** Icon names of `panel` and `objectAction` rows; `rail` limits to rail panels. */
function iconNames(manifest: Record<string, unknown>, rail: boolean): string[] {
  const contributions = Array.isArray(manifest.contributions) ? manifest.contributions : [];
  const names: string[] = [];
  for (const raw of contributions) {
    const c = raw as Record<string, unknown>;
    if (typeof c.icon !== 'string') continue;
    if (rail ? c.kind === 'panel' && c.placement === 'rail' : c.kind === 'panel' || c.kind === 'objectAction') {
      names.push(c.icon);
    }
  }
  return names;
}

export type Release = {
  id: string;
  version: string;
  slot: 'current' | 'previous';
  /** Import specifier, always built from the directory name. */
  specifier: string;
  hostManifest: Record<string, unknown>;
};

type ReadJson = (path: string) => unknown;
type ListDirs = (path: string) => string[];
type Exists = (path: string) => boolean;

export type SourceTree = { readJson: ReadJson; listDirs: ListDirs; exists: Exists };

const NODE_TREE: SourceTree = {
  readJson: (path) => JSON.parse(readFileSync(path, 'utf8')),
  listDirs: (path) =>
    existsSync(path)
      ? readdirSync(path, { withFileTypes: true })
          .filter((d) => d.isDirectory())
          .map((d) => d.name)
      : [],
  exists: existsSync,
};

function readRelease(
  tree: SourceTree,
  dir: string,
  packageDir: string,
  slot: Release['slot']
): Release {
  const manifestPath = join(dir, 'rox-extension.json');
  const raw = tree.readJson(manifestPath);
  if (typeof raw !== 'object' || raw === null) {
    throw new Error(`${manifestPath}: not a JSON object`);
  }
  const manifest = raw as Record<string, unknown>;
  if (manifest.manifestVersion !== '0.1' && manifest.manifestVersion !== '0.2') {
    throw new Error(`${manifestPath}: manifestVersion must be "0.1" or "0.2"`);
  }
  if (manifest.id !== packageDir || !ID_PATTERN.test(packageDir)) {
    throw new Error(`${manifestPath}: id must equal the directory name "${packageDir}"`);
  }
  if (typeof manifest.version !== 'string') {
    throw new Error(`${manifestPath}: version is missing`);
  }
  if (!tree.exists(join(dir, 'index.ts')) && !tree.exists(join(dir, 'index.tsx'))) {
    throw new Error(`${dir}: index.ts or index.tsx is missing`);
  }
  for (const icon of iconNames(manifest, false)) {
    if (!(icon in PANEL_ICON_FILES)) {
      throw new Error(`${manifestPath}: unknown icon "${icon}"`);
    }
  }
  const hostManifest: Record<string, unknown> = {};
  for (const field of HOST_FIELDS) {
    if (manifest[field] !== undefined) hostManifest[field] = manifest[field];
  }
  const specifier =
    slot === 'current'
      ? `@app/extensions/${packageDir}`
      : `@app/extensions/${packageDir}/previous`;
  return { id: packageDir, version: manifest.version, slot, specifier, hostManifest };
}

export function collectReleases(tree: SourceTree, extensionsDir: string): Release[] {
  const releases: Release[] = [];
  for (const packageDir of tree.listDirs(extensionsDir).sort()) {
    const dir = join(extensionsDir, packageDir);
    const current = readRelease(tree, dir, packageDir, 'current');
    releases.push(current);
    const previousDir = join(dir, 'previous');
    if (tree.exists(join(previousDir, 'rox-extension.json'))) {
      const previous = readRelease(tree, previousDir, packageDir, 'previous');
      if (previous.version === current.version) {
        throw new Error(`${packageDir}: previous release repeats version ${current.version}`);
      }
      releases.push(previous);
    }
    const extra = tree.listDirs(dir).filter((d) => d !== 'previous' && d !== 'locales');
    if (extra.some((d) => tree.exists(join(dir, d, 'rox-extension.json')))) {
      throw new Error(`${packageDir}: a build carries at most 2 releases`);
    }
  }
  return releases;
}

const HEADER = `// Generated by apps/web/scripts/generate-extension-entries.ts. Do not edit.
// Regenerate: bun run gen-extension-entries. CI: bun run gen-extension-entries --check.
`;

export function renderEntries(releases: readonly Release[]): string {
  const rows = releases
    .map(
      (r) =>
        `  {\n    id: '${r.id}',\n    version: '${r.version}',\n    load: () => import('${r.specifier}'),\n  },`
    )
    .join('\n');
  const body = rows.length > 0 ? `[\n${rows}\n]` : '[]';
  return `${HEADER}//
// One row per bundled release (at most 2 per package: current and previous).
// Each \`load\` is a literal \`import()\`, so Rolldown emits one lazy chunk per
// release and no package code reaches the startup graph.

import type { ExtensionEntry } from './core/types';

export const EXTENSION_ENTRIES: readonly ExtensionEntry[] = ${body};
`;
}

export function renderManifests(releases: readonly Release[]): string {
  const data = JSON.stringify(
    releases.map((r) => r.hostManifest),
    null,
    2
  );
  return `${HEADER}//
// Host and catalog fields of every bundled release, copied from rox-extension.json.
// Data only: the host shows menu rows from it while package chunks stay cold.

import type { HostManifest } from './core/types';

export const EXTENSION_MANIFESTS: readonly HostManifest[] = ${data} satisfies readonly HostManifest[];
`;
}

export function renderRailIcons(releases: readonly Release[]): string {
  const names = [...new Set(releases.flatMap((r) => iconNames(r.hostManifest, true)))].sort();
  const ident = (name: string) =>
    `${name.replace(/-([a-z0-9])/g, (_, c: string) => c.toUpperCase())}Icon`;
  // Imports in path order and bare keys where valid, as the formatter writes them.
  const imports = names
    .map((name) => ({ name, path: `@icon/system/regular/${PANEL_ICON_FILES[name]}.svg` }))
    .sort((a, b) => (a.path === b.path ? 0 : a.path < b.path ? -1 : 1))
    .map(({ name, path }) => `import ${ident(name)} from '${path}';`)
    .join('\n');
  const key = (name: string) => (/^[a-z][a-z0-9]*$/.test(name) ? name : `'${name}'`);
  const rows = names.map((name) => `  ${key(name)}: ${ident(name)},`).join('\n');
  const body = rows.length > 0 ? `{\n${rows}\n}` : '{}';
  return `${HEADER}//
// The icon of every rail panel a bundled release declares, by manifest icon name.
// Only rail icons: the rail is on the first screen, other panels are not.

${imports}${imports.length > 0 ? '\n' : ''}import type { Component, JSX } from 'solid-js';

export const RAIL_PANEL_ICONS: Readonly<
  Record<string, Component<JSX.SvgSVGAttributes<SVGSVGElement>>>
> = ${body};
`;
}

function main() {
  const root = new URL('..', import.meta.url).pathname;
  const extensionsDir = join(root, 'src/extensions');
  const hostDir = join(root, 'src/lib/extension-host');
  const releases = collectReleases(NODE_TREE, extensionsDir);
  const outputs: [string, string][] = [
    [join(hostDir, 'entries.generated.ts'), renderEntries(releases)],
    [join(hostDir, 'manifests.generated.ts'), renderManifests(releases)],
    [join(hostDir, 'rail-icons.generated.ts'), renderRailIcons(releases)],
  ];
  const check = process.argv.includes('--check');
  let stale = false;
  for (const [path, content] of outputs) {
    const current = existsSync(path) ? readFileSync(path, 'utf8') : '';
    if (current === content) continue;
    if (check) {
      console.error(`${path} is stale. Run: bun run gen-extension-entries`);
      stale = true;
    } else {
      writeFileSync(path, content);
    }
  }
  if (stale) process.exit(1);
}

if (import.meta.main) main();
