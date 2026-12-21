/**
 * Scaffolds a compliant Rox SolidJS extension package using
 * `@rox-one/extension-sdk/ui`, en/ru locale catalogs, `rox-extension.json`,
 * and a conformance unit test.
 *
 * Usage:
 *   bun apps/web/scripts/new-extension.ts --id rox.sample --name "Sample" [--namespace extSample] [--out-dir apps/web/src/extensions] [--dry-run]
 */
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

export interface ScaffoldExtensionOptions {
  readonly id: string;
  readonly name?: string;
  readonly namespace?: string;
  readonly outDir?: string;
  readonly dryRun?: boolean;
}

export interface ScaffoldResult {
  readonly targetDir: string;
  readonly dryRun: boolean;
  readonly files: readonly { readonly path: string; readonly content: string }[];
}

const PACKAGE_ID_PATTERN = /^[a-z0-9][a-z0-9.-]{1,62}[a-z0-9]$/;
const DEFAULT_OUT_DIR = 'apps/web/src/extensions';

function toTitleCase(input: string): string {
  return input
    .split(/[._-]+/)
    .filter((part) => part.length > 0)
    .map((part) => part[0].toUpperCase() + part.slice(1))
    .join(' ');
}

function toNamespace(id: string): string {
  const cleaned = id.replace(/^rox\./, '');
  const parts = cleaned.split(/[._-]+/).filter((part) => part.length > 0);
  const camel = parts
    .map((part) => part[0].toUpperCase() + part.slice(1))
    .join('');
  return `ext${camel || 'Extension'}`;
}

function toSlug(id: string): string {
  const last = id.split('.').at(-1) ?? id;
  return last.replace(/[^a-z0-9-]/g, '-');
}

function buildFiles(
  id: string,
  displayName: string,
  namespace: string,
  slug: string
): { path: string; content: string }[] {
  const manifest = {
    manifestVersion: '0.1',
    id,
    publisher: {
      id: id.split('.')[0] ?? 'rox',
      name: toTitleCase(id.split('.')[0] ?? 'rox'),
    },
    version: '0.1.0',
    display: {
      nameKey: 'card_name',
      summaryKey: 'card_summary',
      descriptionKey: 'card_description',
      icon: 'sparkle',
      categories: ['tools'],
    },
    compatibility: {
      rox: { min: '2026.4.28.0', below: '2027.1.0.0' },
      sdk: { min: '0.2.0', below: '0.3.0' },
    },
    platforms: ['web', 'desktop'],
    locales: {
      namespace,
      supported: ['en', 'ru'],
    },
    execution: {
      kind: 'bundled',
      web: true,
      server: false,
    },
    contributions: [
      {
        kind: 'panel',
        id: 'main-panel',
        titleKey: 'panel_main',
        placement: 'side-panel',
        handler: 'mainPanel',
      },
      {
        kind: 'command',
        id: 'open-main-panel',
        titleKey: 'command_open',
        handler: 'openMainPanel',
      },
    ],
    permissions: [],
    license: 'MIT',
    source: {
      kind: 'original',
    },
  };

  const enLocale = {
    card_name: displayName,
    card_summary: `${displayName} extension`,
    card_description: `Interactive workspace panel provided by ${displayName}.`,
    panel_main: displayName,
    command_open: `Open ${displayName}`,
    panel_action_label: 'Ping host',
    panel_status_ready: 'Ready',
    toast_opened: `${displayName} opened`,
  };

  const ruLocale = {
    card_name: displayName,
    card_summary: `Расширение ${displayName}`,
    card_description: `Интерактивная панель пространства ${displayName}.`,
    panel_main: displayName,
    command_open: `Открыть ${displayName}`,
    panel_action_label: 'Проверить хост',
    panel_status_ready: 'Готово',
    toast_opened: `${displayName} открыто`,
  };

  const indexTs = `import { defineExtension, type Host } from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { MainPanel } from './views/main-panel';

export default defineExtension(manifest, {
  activate() {},
  deactivate() {},
  handlers: {
    openMainPanel: async (host: Host) => {
      await host.ui.open('main-panel');
      host.ui.toast('toast_opened');
    },
    mainPanel: MainPanel,
  },
});
`;

  const mainPanelTsx = `import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import type { JSX } from 'solid-js';

export function MainPanel(props: ComponentProps): JSX.Element {
  const t = useHostTranslate(props.host);

  return (
    <Card variant="outlined">
      <Card.Header>
        <div class="flex items-center justify-between gap-2">
          <span class="text-sm font-medium text-ink">{t('panel_main')}</span>
          <Badge size="sm" variant="secondary">
            {t('panel_status_ready')}
          </Badge>
        </div>
      </Card.Header>
      <Card.Body>
        <div class="flex flex-col gap-2">
          <p class="text-xs text-ink-muted">{t('card_description')}</p>
          <Button
            size="sm"
            variant="secondary"
            onClick={() => props.host.ui.toast('toast_opened')}
          >
            {t('panel_action_label')}
          </Button>
        </div>
      </Card.Body>
    </Card>
  );
}
`;

  const testTs = `import {
  type ExtensionManifest,
  runConformanceSuite,
} from '@rox-one/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import ext from './index';
import en from './locales/en.json';
import ru from './locales/ru.json';
import manifest from './rox-extension.json';

describe('${id} conformance', () => {
  it('passes SDK conformance checks', async () => {
    const report = await runConformanceSuite({
      manifest: manifest as ExtensionManifest,
      webModule: ext,
      locales: { en, ru },
    });
    expect(report.passed).toBe(true);
    expect(report.checks.every((check) => check.passed)).toBe(true);
  });
});
`;

  return [
    {
      path: 'rox-extension.json',
      content: `${JSON.stringify(manifest, null, 2)}\n`,
    },
    {
      path: 'locales/en.json',
      content: `${JSON.stringify(enLocale, null, 2)}\n`,
    },
    {
      path: 'locales/ru.json',
      content: `${JSON.stringify(ruLocale, null, 2)}\n`,
    },
    { path: 'index.ts', content: indexTs },
    { path: 'views/main-panel.tsx', content: mainPanelTsx },
    { path: `${slug}.test.ts`, content: testTs },
  ];
}

export function scaffoldExtension(
  options: ScaffoldExtensionOptions
): ScaffoldResult {
  if (!PACKAGE_ID_PATTERN.test(options.id)) {
    throw new Error(
      `Invalid extension id "${options.id}". Expected lowercase alphanumeric segments separated by . or -.`
    );
  }
  const outRoot = resolve(options.outDir ?? DEFAULT_OUT_DIR);
  const targetDir = join(outRoot, options.id);
  if (!options.dryRun && existsSync(targetDir)) {
    throw new Error(`Target directory already exists: ${targetDir}`);
  }
  const displayName = options.name?.trim() || toTitleCase(toSlug(options.id));
  const namespace = options.namespace?.trim() || toNamespace(options.id);
  const slug = toSlug(options.id);
  const files = buildFiles(options.id, displayName, namespace, slug).map(
    (file) => ({
      path: join(targetDir, file.path),
      content: file.content,
    })
  );

  if (!options.dryRun) {
    mkdirSync(join(targetDir, 'locales'), { recursive: true });
    mkdirSync(join(targetDir, 'views'), { recursive: true });
    for (const file of files) {
      writeFileSync(file.path, file.content, 'utf8');
    }
  }
  return { targetDir, dryRun: Boolean(options.dryRun), files };
}

function parseCliArgs(argv: readonly string[]): ScaffoldExtensionOptions | null {
  let id: string | undefined;
  let name: string | undefined;
  let namespace: string | undefined;
  let outDir: string | undefined;
  let dryRun = false;

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--help' || arg === '-h') return null;
    if (arg === '--dry-run') {
      dryRun = true;
      continue;
    }
    const next = argv[i + 1];
    if (arg === '--id' && next) {
      id = next;
      i += 1;
    } else if (arg === '--name' && next) {
      name = next;
      i += 1;
    } else if (arg === '--namespace' && next) {
      namespace = next;
      i += 1;
    } else if (arg === '--out-dir' && next) {
      outDir = next;
      i += 1;
    } else {
      throw new Error(`Unknown or incomplete argument: ${arg}`);
    }
  }
  if (!id) {
    throw new Error('Missing required --id <package.id> argument.');
  }
  return { id, name, namespace, outDir, dryRun };
}

if (import.meta.main) {
  const options = parseCliArgs(Bun.argv.slice(2));
  if (!options) {
    console.log(
      'Usage: bun apps/web/scripts/new-extension.ts --id <package.id> [--name "Display Name"] [--namespace extName] [--out-dir apps/web/src/extensions] [--dry-run]'
    );
    process.exit(0);
  }
  const result = scaffoldExtension(options);
  console.log(
    `${result.dryRun ? '[dry-run] Would scaffold' : 'Scaffolded'} ${result.targetDir}`
  );
  for (const file of result.files) {
    console.log(`  - ${file.path}`);
  }
}
