// Web tests for `rox.github-agent` (B04): acceptance, negative, revoke/cleanup, diagnose, rollback.

import type { ExtensionManifest, Host } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  getExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { fireEvent, render } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import moduleCurrent from './index';
import {
  attachDiffFragment,
  type CachedGithubItem,
  deleteAllGithubData,
  extractLineRangeFromPatch,
  formatDiffContext,
  getConnectionReadiness,
  loadAllowedItems,
  revokeRepositoryCache,
  summarizeChecks,
} from './model';
import modulePrev from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { GithubItemsPanel, githubListenerCount } from './views';

const manifest = rawManifest as unknown as ExtensionManifest;
const prevManifest = rawPrevManifest as unknown as ExtensionManifest;

const toWebManifest = (m: ExtensionManifest): ExtensionManifest => ({
  ...m,
  contributions: m.contributions.filter(
    (c) =>
      c.kind !== 'agentTool' &&
      c.kind !== 'backgroundTask' &&
      c.kind !== 'executorAdapter'
  ),
});

function makeFakeHost(
  allowedRepos: string[],
  seeded: Record<string, unknown>,
  perms = [
    'sessions.read',
    'sessions.start',
    'connections.use',
    'network.connect',
  ]
): Host {
  const store = new Map<string, unknown>(Object.entries(seeded));
  return {
    context: {
      packageId: 'rox.github-agent',
      version: '0.1.1',
      profileId: 'p1',
      installId: 'i1',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      openBeside: async () => {},
      toast: () => {},
      t: (k) => k,
    },
    data: {} as Host['data'],
    storage: {
      get: async <T,>(key: string) =>
        store.has(key)
          ? { value: store.get(key) as T, revision: 1 }
          : undefined,
      set: async (key, value) => {
        store.set(key, value);
        return { revision: 1 };
      },
      delete: async (key) => {
        store.delete(key);
      },
      list: async (opts) =>
        [...store.keys()]
          .filter((k) => k.startsWith(opts?.prefix ?? ''))
          .sort(),
    },
    permissions: { has: (c) => perms.includes(c), onChange: () => () => {} },
    settings: {
      get: <T,>(k: string) =>
        (k === 'allowed-repos' ? allowedRepos : true) as T,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

function installTestUiKit(): void {
  const base = getExtensionUiKit();
  const makeBox =
    () =>
    (props: {
      'data-testid'?: string;
      class?: string;
      children?: JSX.Element;
    }) => (
      <div data-testid={props['data-testid']} class={props.class}>
        {props.children}
      </div>
    );
  const ButtonStub = (props: {
    'data-testid'?: string;
    onClick?: () => void;
    children?: JSX.Element;
  }) => (
    <button
      type="button"
      data-testid={props['data-testid']}
      onClick={props.onClick}
    >
      {props.children}
    </button>
  );
  const InputStub = (props: {
    type?: string;
    'data-testid'?: string;
    'aria-label'?: string;
    value?: string;
    onInput?: (e: InputEvent & { currentTarget: HTMLInputElement }) => void;
  }) => (
    <input
      type={props.type ?? 'text'}
      data-testid={props['data-testid']}
      aria-label={props['aria-label']}
      value={props.value}
      onInput={props.onInput}
    />
  );
  const BadgeStub = (props: {
    'data-testid'?: string;
    children?: JSX.Element;
  }) => <span data-testid={props['data-testid']}>{props.children}</span>;
  const CountBadgeStub = (props: { count: number }) => (
    <span>{props.count}</span>
  );
  const PanelStub = Object.assign(makeBox(), {
    Header: makeBox(),
    Toolbar: makeBox(),
    Body: makeBox(),
    Footer: makeBox(),
  });
  const SplitPanelStub = Object.assign(makeBox(), {
    Root: makeBox(),
    Header: makeBox(),
    Toolbar: makeBox(),
    Body: makeBox(),
    Footer: makeBox(),
  });
  const CardStub = Object.assign(makeBox(), {
    Header: makeBox(),
    Body: makeBox(),
    Footer: makeBox(),
  });
  const SelectStub = Object.assign(makeBox(), {
    Trigger: makeBox(),
    Value: () => <span />,
    Icon: () => null,
    Content: () => null,
    Listbox: () => null,
  });
  const TabsStub = (props: {
    options?: readonly { value: string; label: string }[];
    onChange?: (value: string) => void;
  }) => (
    <div>
      <For each={props.options}>
        {(opt) => (
          <button type="button" onClick={() => props.onChange?.(opt.value)}>
            {opt.label}
          </button>
        )}
      </For>
    </div>
  );
  const DiffViewStub = {
    Root: makeBox(),
    Stack: () => <div data-testid="diff-stack-stub" />,
    StyleToggle: () => null,
    CollapseAll: () => null,
  };
  const kit: ExtensionUiKit = {
    ...base,
    Card: CardStub,
    Panel: PanelStub,
    SplitPanel: SplitPanelStub,
    Button: ButtonStub,
    Input: InputStub,
    Badge: BadgeStub,
    CountBadge: CountBadgeStub,
    Select: SelectStub,
    Tabs: TabsStub,
    DiffView: DiffViewStub,
    EmptyStatePanel: (props: { title?: string; description?: string }) => (
      <div>
        <span>{props.title}</span>
        <span>{props.description}</span>
      </div>
    ),
  };
  registerExtensionUiKit(kit);
}

describe('rox.github-agent web (B04)', () => {
  beforeEach(() => installTestUiKit());
  afterEach(() => resetExtensionUiKit());

  it('success: renders allowed PR items and formats exact diff fragment', async () => {
    const prItem: CachedGithubItem = {
      repo: 'acme/app',
      kind: 'pr',
      number: 7,
      title: 'Harden session token check',
      state: 'open',
      labels: ['security'],
      htmlUrl: 'https://github.com/acme/app/pull/7',
      updatedAt: '2026-12-02T09:00:00Z',
      syncedAt: 1000,
    };
    const host = makeFakeHost(['acme/app'], { 'items/acme/app': [prItem] });
    const panel = render(() => GithubItemsPanel({ host }));
    const list = await panel.findByTestId('github-items-list');
    expect(list.textContent).toContain('Harden session token check');
    panel.unmount();

    const ctx = formatDiffContext({
      repo: 'acme/app',
      number: 7,
      title: prItem.title,
      state: prItem.state,
      filePath: 'src/auth.rs',
      startLine: 10,
      endLine: 13,
      hunk: '+    if tok.expired() { return false; }',
    });
    expect(ctx).toContain('acme/app#7');
    expect(ctx).toContain('src/auth.rs:10-13');
    expect(ctx).toContain('if tok.expired()');
  });

  it('negative: disallowed repo items never appear in search and diagnose flags missing config', async () => {
    const secretItem: CachedGithubItem = {
      repo: 'acme/secret',
      kind: 'issue',
      number: 1,
      title: '<img src=x onerror=alert(1)> Secret leak',
      state: 'open',
      labels: [],
      htmlUrl: 'https://github.com/acme/secret/issues/1',
      updatedAt: '2026-12-02T09:00:00Z',
      syncedAt: 1000,
    };
    const host = makeFakeHost(
      ['acme/app'],
      { 'items/acme/secret': [secretItem] },
      ['sessions.read']
    );
    expect(await loadAllowedItems(host)).toEqual([]);

    const diags = await moduleCurrent.diagnose!(host);
    expect(diags.map((d) => d.code)).toContain('permission_revoked');
    expect(diags.map((d) => d.code)).toContain('github_not_linked');
  });

  it('cleanup: revoke clears cache immediately, disable leaves 0 registrations, delete-data empties store', async () => {
    const host = makeFakeHost(['acme/app'], {
      'items/acme/app': [
        {
          repo: 'acme/app',
          kind: 'pr',
          number: 7,
          title: 'PR',
          state: 'open',
          labels: [],
          htmlUrl: '',
          updatedAt: '',
          syncedAt: 1,
        },
      ],
      'links/acme/app/pr/7': { sessionId: 's1' },
    });
    expect(await revokeRepositoryCache(host, 'acme/app')).toBe(2);
    expect(await loadAllowedItems(host)).toEqual([]);
    expect(await deleteAllGithubData(host)).toBe(0);

    const testHost = createTestHost({
      manifest: toWebManifest(manifest),
      module: moduleCurrent,
    });
    await testHost.activate();
    expect(testHost.registrations()).toMatchObject({
      panel: 1,
      objectAction: 1,
      command: 1,
      settingsPage: 1,
      eventHandler: 1,
    });
    await testHost.deactivate();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(githubListenerCount()).toBe(0);

    // Rollback release activates cleanly too.
    const prevHost = createTestHost({
      manifest: toWebManifest(prevManifest),
      module: modulePrev,
    });
    await prevHost.activate();
    expect(prevManifest.version).toBe('0.1.2');
    expect(manifest.version).toBe('0.2.0');
    expect(manifest.manifestVersion).toBe('0.2');
    await prevHost.deactivate();
  });

  it('inspector: summarizes PR checks, reports readiness, and attaches validated diff fragment', async () => {
    const patch = [
      'diff --git a/src/auth.rs b/src/auth.rs',
      '--- a/src/auth.rs',
      '+++ b/src/auth.rs',
      '@@ -9,3 +9,5 @@',
      ' fn check(tok: &Token) -> bool {',
      '-    !tok.raw.is_empty()',
      '+    if tok.expired() {',
      '+        return false;',
      '+    }',
      ' }',
    ].join('\n');
    const prItem: CachedGithubItem = {
      repo: 'acme/app',
      kind: 'pr',
      number: 7,
      title: 'Harden session token check',
      state: 'open',
      labels: ['security'],
      htmlUrl: 'https://github.com/acme/app/pull/7',
      updatedAt: '2026-12-02T09:00:00Z',
      syncedAt: 1000,
      reviewDecision: 'approved',
      checks: [
        { name: 'ci/unit', status: 'completed', conclusion: 'success' },
        { name: 'ci/lint', status: 'completed', conclusion: 'failure' },
      ],
      files: [
        {
          path: 'src/auth.rs',
          kind: 'modified',
          additions: 3,
          deletions: 1,
        },
      ],
      patch,
    };

    const summary = summarizeChecks(prItem.checks);
    expect(summary).toMatchObject({
      total: 2,
      passed: 1,
      failed: 1,
      overall: 'failing',
    });

    const host = makeFakeHost(['acme/app'], { 'items/acme/app': [prItem] });
    expect(getConnectionReadiness(host).status).toBe('ready');
    const extracted = extractLineRangeFromPatch(patch, 'src/auth.rs', 10, 12);
    expect(extracted).toContain('if tok.expired()');

    const attached = await attachDiffFragment(
      host,
      prItem,
      'src/auth.rs',
      10,
      12
    );
    expect('context' in attached).toBe(true);
    if ('context' in attached) {
      expect(attached.context).toContain('src/auth.rs:10-12');
    }

    const panel = render(() => GithubItemsPanel({ host }));
    expect(await panel.findByTestId('github-item-inspector')).toBeTruthy();
    expect(panel.getByTestId('github-checks-list').textContent).toContain(
      'ci/unit'
    );
    expect(panel.getByTestId('github-diff-section')).toBeTruthy();
    expect(panel.getByTestId('github-readiness-badge').textContent).toContain(
      'ui_connection_ready'
    );
    fireEvent.input(panel.getByTestId('diff-start-line-input'), {
      target: { value: '10' },
    });
    fireEvent.input(panel.getByTestId('diff-end-line-input'), {
      target: { value: '12' },
    });
    fireEvent.click(panel.getByTestId('attach-diff-btn'));
    expect(await panel.findByTestId('diff-attach-status')).toBeTruthy();
    panel.unmount();

    const missingHost = makeFakeHost([], {}, ['sessions.read']);
    expect(getConnectionReadiness(missingHost).status).toBe(
      'missing_permissions'
    );
    const bannerPanel = render(() => GithubItemsPanel({ host: missingHost }));
    expect(bannerPanel.getByTestId('github-readiness-banner')).toBeTruthy();
    bannerPanel.unmount();
  });
});
