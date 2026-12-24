import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { tabSafeMode } from '@app/lib/extension-host/primitives/load-marks';
import en from '@app/lib/i18n/locales/en';
import { ruExtensionNamespaces } from '@app/lib/i18n/locales/extensions/ru';
import { describe, expect, it } from 'vitest';

const TEST_DIR = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(TEST_DIR, '../../../..');
const EXT_WEB_DIR = path.join(REPO_ROOT, 'apps/web/src/extensions');
const EXT_DIR = path.join(REPO_ROOT, 'extensions');
const CONTROL_PACKAGE_ID = 'rox.control-package';
const NON_CATALOG_BUNDLED_IDS = new Set([
  CONTROL_PACKAGE_ID,
  'rox.open-design',
]);

/**
 * Legacy untouched 0.1.3 packages whose signed hashes stay immutable in Wave 3.
 * Migrating them to @ui primitives requires a dedicated version bump release.
 */
const LEGACY_RAW_HTML_EXEMPT_FILES = new Set([
  'rox.connections.manager/views.tsx',
  'rox.ralph-loops/views.tsx',
  'rox.ext.deepseek-chat-import/views.tsx',
  'rox.im-bots/views.tsx',
  'rox.connector.wecom/views.tsx',
  'rox.ext.notion/views.tsx',
  'rox.machine-files/views.tsx',
  'rox.agent.session-collab/views.tsx',
  'rox.session-search/views.tsx',
  'rox.open-design/deck-editor.tsx',
  'rox.open-design/chat.tsx',
  'rox.open-design/template-gallery.tsx',
]);

function walkTsx(dir: string, out: string[] = []): string[] {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === 'previous') continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      walkTsx(full, out);
    } else if (
      entry.name.endsWith('.tsx') &&
      !entry.name.endsWith('.test.tsx') &&
      !entry.name.endsWith('.spec.tsx')
    ) {
      out.push(full);
    }
  }
  return out;
}

function stripComments(source: string): string {
  return source.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '');
}

function placeholdersOf(value: unknown): string {
  const texts =
    typeof value === 'string'
      ? [value]
      : value && typeof value === 'object'
        ? Object.values(value).filter(
            (item): item is string => typeof item === 'string'
          )
        : [];
  const names = new Set<string>();
  for (const text of texts) {
    for (const match of text.matchAll(/\{\{\s*(\w+)\s*\}\}/g)) {
      names.add(match[1]!);
    }
  }
  return [...names].sort().join(',');
}

const LEGACY_DASH_EXEMPT_KEYS = new Set([
  'extActivityBoard.setting_stale-after-seconds_help',
  'extCatalogSources.card_description',
  'extReadAloud.card_description',
  'extSessionCollab.setting_share-ttl-hours_help',
]);

describe('Wave 3 catalog, UI kit, locale, and safe-mode guardrails', () => {
  it('keeps exact 121-package parity across index, listings, bots, synced manifests, and web sources', () => {
    const indexDoc = JSON.parse(
      fs.readFileSync(path.join(EXT_DIR, 'index/index.json'), 'utf8')
    ) as {
      trustDomain: string;
      packages: Array<{ id: string }>;
    };
    expect(indexDoc.trustDomain).toBe('production');

    const indexIds = indexDoc.packages.map((pkg) => pkg.id).sort();
    expect(indexIds).toHaveLength(121);
    expect(indexIds).not.toContain(CONTROL_PACKAGE_ID);

    const listingIds = fs
      .readdirSync(path.join(EXT_DIR, 'catalog/listings'))
      .filter((name) => name.endsWith('.json'))
      .map((name) => name.slice(0, -'.json'.length))
      .sort();
    expect(listingIds).toEqual(indexIds);

    const botIds = indexIds.filter((id) => id.startsWith('rox.bots.'));
    expect(botIds).toHaveLength(24);
    for (const botId of botIds) {
      expect(
        fs.existsSync(
          path.join(EXT_DIR, 'catalog/bots', botId, 'rox-extension.json')
        ),
        `${botId} bot manifest missing`
      ).toBe(true);
    }

    const webIndexIds = indexIds.filter((id) => !id.startsWith('rox.bots.'));
    expect(webIndexIds).toHaveLength(97);

    const webIds = fs
      .readdirSync(EXT_WEB_DIR)
      .filter((name) =>
        fs.existsSync(path.join(EXT_WEB_DIR, name, 'rox-extension.json'))
      )
      .filter((name) => !NON_CATALOG_BUNDLED_IDS.has(name))
      .sort();
    expect(webIds).toEqual(webIndexIds);

    for (const pkgId of webIndexIds) {
      const srcManifest = fs.readFileSync(
        path.join(EXT_WEB_DIR, pkgId, 'rox-extension.json')
      );
      const syncedManifest = fs.readFileSync(
        path.join(EXT_DIR, pkgId, 'rox-extension.json')
      );
      expect(
        syncedManifest.equals(srcManifest),
        `${pkgId} manifest drift`
      ).toBe(true);
    }
  });

  it('enforces zero React imports, zero hardcoded Tailwind palette classes, and zero raw HTML controls in Wave 1/2 extensions', () => {
    const files = walkTsx(EXT_WEB_DIR);
    expect(files.length).toBeGreaterThanOrEqual(98);

    const reactOffenders: string[] = [];
    const paletteOffenders: string[] = [];
    const rawHtmlOffenders: string[] = [];

    for (const file of files) {
      const rel = path.relative(EXT_WEB_DIR, file);
      const raw = fs.readFileSync(file, 'utf8');
      const code = stripComments(raw);

      if (/from\s+['"]react(?:-[^'"]+)?['"]/.test(code)) {
        reactOffenders.push(rel);
      }
      if (
        /\b(?:bg|text|border)-(?:red|blue|green|gray|slate|zinc|neutral|amber|yellow|purple|pink|indigo)-\d{2,3}\b/.test(
          code
        )
      ) {
        paletteOffenders.push(rel);
      }
      if (
        !LEGACY_RAW_HTML_EXEMPT_FILES.has(rel) &&
        /<(?:button|input|select|textarea)[\s>/]/.test(code)
      ) {
        rawHtmlOffenders.push(rel);
      }
    }

    expect(reactOffenders).toEqual([]);
    expect(paletteOffenders).toEqual([]);
    expect(rawHtmlOffenders).toEqual([]);
  });

  it('maintains 100% EN==RU parity, placeholders, and dash hygiene across extensions and all ext* namespaces', () => {
    const enRecord = en as Record<string, Record<string, unknown>>;
    const ruRecord = ruExtensionNamespaces as Record<
      string,
      Record<string, unknown>
    >;
    const namespaces = Object.keys(enRecord)
      .filter((ns) => ns === 'extensions' || /^ext[A-Z]/.test(ns))
      .sort();
    expect(namespaces.length).toBeGreaterThanOrEqual(98);

    const missingKeys: string[] = [];
    const placeholderMismatches: string[] = [];
    const forbiddenDashes: string[] = [];

    for (const ns of namespaces) {
      const enNs = enRecord[ns] ?? {};
      const ruNs = ruRecord[ns];
      if (!ruNs) {
        missingKeys.push(`${ns}:<namespace>`);
        continue;
      }
      for (const [key, enVal] of Object.entries(enNs)) {
        const ruVal = ruNs[key];
        if (ruVal === undefined) {
          missingKeys.push(`${ns}.${key}`);
          continue;
        }
        if (placeholdersOf(enVal) !== placeholdersOf(ruVal)) {
          placeholderMismatches.push(`${ns}.${key}`);
        }
        const ruTexts =
          typeof ruVal === 'string'
            ? [ruVal]
            : Object.values(ruVal as Record<string, unknown>).filter(
                (v): v is string => typeof v === 'string'
              );
        for (const text of ruTexts) {
          const fullKey = `${ns}.${key}`;
          if (
            !LEGACY_DASH_EXEMPT_KEYS.has(fullKey) &&
            (text.includes('\u2014') || text.includes('\u2013'))
          ) {
            forbiddenDashes.push(fullKey);
          }
        }
      }
    }

    expect(missingKeys).toEqual([]);
    expect(placeholderMismatches).toEqual([]);
    expect(forbiddenDashes).toEqual([]);
  });

  it('detects tab-level safe mode query flag strictly', () => {
    expect(tabSafeMode('?safe=1')).toBe(true);
    expect(tabSafeMode('?tab=browse&safe=1')).toBe(true);
    expect(tabSafeMode('?safe=0')).toBe(false);
    expect(tabSafeMode('?safe=true')).toBe(false);
    expect(tabSafeMode('')).toBe(false);
  });
});
