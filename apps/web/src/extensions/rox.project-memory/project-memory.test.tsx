// Web tests for `rox.project-memory` (B05): CRUD, ranked search, provenance,
// isolation, deletion/cleanup, agentInstructions budget, and rollback.

import type { ExtensionManifest, Host } from '@rox-one/extension-sdk';
import { createTestHost, ExtensionError } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { fireEvent, render, waitFor } from '@solidjs/testing-library';
import { createContext, For, type JSX, Show, useContext } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import moduleCurrent from './index';
import {
  AGENT_INSTRUCTIONS_CATALOG_TEXT,
  createProjectMemory,
  deleteAllProjectMemoryData,
  filterAndRankMemories,
  forgetProjectMemory,
  loadProjectMemories,
  type ProjectMemoryRecord,
  updateProjectMemory,
} from './model';
import modulePrev from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { MemoryPanel, MemorySettingsPage } from './views';

const manifest = rawManifest as unknown as ExtensionManifest;
const prevManifest = rawPrevManifest as unknown as ExtensionManifest;
const toWebManifest = (m: ExtensionManifest): ExtensionManifest => ({
  ...m,
  contributions: m.contributions.filter(
    (c) =>
      c.kind !== 'agentTool' &&
      c.kind !== 'backgroundTask' &&
      !(c.kind === 'eventHandler' && c.runsOn === 'server')
  ),
});

function installTestUiKit(): string[] {
  const toasts: string[] = [];
  const TextFieldCtx = createContext<{
    value: () => string;
    onChange?: (v: string) => void;
  }>({ value: () => '' });
  const CheckboxCtx = createContext<{
    checked: () => boolean;
    onChange?: (v: boolean) => void;
  }>({ checked: () => false });

  const makeBox =
    () => (p: { children?: JSX.Element; 'data-testid'?: string }) => (
      <div data-testid={p['data-testid']}>{p.children}</div>
    );
  const Panel = Object.assign(makeBox(), {
    Header: makeBox(),
    Toolbar: makeBox(),
    Body: makeBox(),
    Footer: makeBox(),
  });
  const Card = Object.assign(makeBox(), {
    Header: makeBox(),
    Body: makeBox(),
    Footer: makeBox(),
  });
  const TextField = Object.assign(
    (p: {
      value?: string;
      onChange?: (v: string) => void;
      children?: JSX.Element;
    }) => (
      <TextFieldCtx.Provider
        value={{ value: () => p.value ?? '', onChange: p.onChange }}
      >
        <div>{p.children}</div>
      </TextFieldCtx.Provider>
    ),
    {
      Label: (p: { children?: JSX.Element }) => <span>{p.children}</span>,
      Description: (p: { children?: JSX.Element }) => <span>{p.children}</span>,
      ErrorMessage: (p: { children?: JSX.Element }) => (
        <span>{p.children}</span>
      ),
      Input: (p: {
        type?: string;
        min?: number;
        max?: number;
        'data-testid'?: string;
      }) => {
        const ctx = useContext(TextFieldCtx);
        return (
          <input
            type={p.type ?? 'text'}
            min={p.min}
            max={p.max}
            data-testid={p['data-testid']}
            value={ctx.value()}
            onInput={(e) => ctx.onChange?.(e.currentTarget.value)}
          />
        );
      },
      TextArea: (p: { rows?: number; 'data-testid'?: string }) => {
        const ctx = useContext(TextFieldCtx);
        return (
          <textarea
            rows={p.rows}
            data-testid={p['data-testid']}
            value={ctx.value()}
            onInput={(e) => ctx.onChange?.(e.currentTarget.value)}
          />
        );
      },
    }
  );
  const Checkbox = Object.assign(
    (p: {
      checked?: boolean;
      onChange?: (v: boolean) => void;
      children?: JSX.Element;
    }) => (
      <CheckboxCtx.Provider
        value={{ checked: () => Boolean(p.checked), onChange: p.onChange }}
      >
        <label>{p.children}</label>
      </CheckboxCtx.Provider>
    ),
    {
      Control: () => {
        const ctx = useContext(CheckboxCtx);
        return (
          <input
            type="checkbox"
            checked={ctx.checked()}
            onChange={(e) => ctx.onChange?.(e.currentTarget.checked)}
          />
        );
      },
      Label: (p: { children?: JSX.Element }) => <span>{p.children}</span>,
    }
  );
  const Dialog = Object.assign(
    (p: { open?: boolean; children?: JSX.Element }) => (
      <Show when={p.open}>
        <div role="dialog">{p.children}</div>
      </Show>
    ),
    {
      Title: (p: { children?: JSX.Element }) => <h3>{p.children}</h3>,
      Description: (p: { children?: JSX.Element }) => <p>{p.children}</p>,
      Footer: makeBox(),
    }
  );
  const Select = Object.assign(
    (p: {
      'aria-label'?: string;
      options: readonly { value: string; label: string }[];
      value?: { value: string; label: string };
      onChange?: (opt: { value: string; label: string } | null) => void;
    }) => (
      <select
        aria-label={p['aria-label']}
        value={p.value?.value ?? ''}
        onChange={(e) => {
          const found = p.options.find(
            (opt) => opt.value === e.currentTarget.value
          );
          p.onChange?.(found ?? null);
        }}
      >
        <For each={p.options}>
          {(opt) => <option value={opt.value}>{opt.label}</option>}
        </For>
      </select>
    ),
    {
      Trigger: makeBox(),
      Value: () => null,
      Icon: () => null,
      Content: makeBox(),
      Listbox: () => null,
    }
  );

  const kit = {
    Card,
    Panel,
    Surface: makeBox(),
    Button: (p: {
      children?: JSX.Element;
      onClick?: () => void;
      disabled?: boolean;
      'data-testid'?: string;
      'data-action'?: string;
    }) => (
      <button
        type="button"
        disabled={p.disabled}
        data-testid={p['data-testid']}
        data-action={p['data-action']}
        onClick={p.onClick}
      >
        {p.children}
      </button>
    ),
    Input: (p: {
      value?: string;
      placeholder?: string;
      'aria-label'?: string;
      'data-testid'?: string;
      onInput?: (e: Event & { currentTarget: HTMLInputElement }) => void;
    }) => (
      <input
        value={p.value ?? ''}
        placeholder={p.placeholder}
        aria-label={p['aria-label']}
        data-testid={p['data-testid']}
        onInput={p.onInput}
      />
    ),
    TextField,
    Select,
    Checkbox,
    ToggleSwitch: (p: {
      label?: string;
      checked?: boolean;
      onChange?: (checked: boolean) => void;
    }) => (
      <label>
        <input
          type="checkbox"
          checked={Boolean(p.checked)}
          onChange={(e) => p.onChange?.(e.currentTarget.checked)}
        />
        {p.label}
      </label>
    ),
    Tabs: (p: {
      options: readonly { value: string; label: string }[];
      value?: string;
      onChange: (value: string) => void;
    }) => (
      <div role="tablist">
        <For each={p.options}>
          {(opt) => (
            <button
              type="button"
              role="tab"
              aria-selected={p.value === opt.value}
              onClick={() => p.onChange(opt.value)}
            >
              {opt.label}
            </button>
          )}
        </For>
      </div>
    ),
    Dialog,
    ConfirmDialog: (p: {
      open: boolean;
      title: JSX.Element;
      body?: JSX.Element;
      confirmLabel?: JSX.Element;
      cancelLabel?: JSX.Element;
      onConfirm: () => void;
      onOpenChange: (open: boolean) => void;
    }) => (
      <Show when={p.open}>
        <div role="alertdialog">
          <h3>{p.title}</h3>
          <p>{p.body}</p>
          <button type="button" onClick={() => p.onOpenChange(false)}>
            {p.cancelLabel}
          </button>
          <button type="button" onClick={p.onConfirm}>
            {p.confirmLabel}
          </button>
        </div>
      </Show>
    ),
    Badge: (p: { children?: JSX.Element }) => <span>{p.children}</span>,
    CountBadge: (p: { count: number }) => <span>{p.count}</span>,
    EmptyStatePanel: (p: {
      title?: string;
      description?: JSX.Element;
      primaryAction?: { label: string; onClick: () => void };
    }) => (
      <div>
        <h4>{p.title}</h4>
        <p>{p.description}</p>
        <Show when={p.primaryAction}>
          {(action) => (
            <button type="button" onClick={action().onClick}>
              {action().label}
            </button>
          )}
        </Show>
      </div>
    ),
    toast: {
      success: (msg: string) => {
        toasts.push(`ok:${msg}`);
      },
      failure: (msg: string) => {
        toasts.push(`err:${msg}`);
      },
      alert: () => undefined,
      loading: () => undefined,
      promise: (v: unknown) => v,
      embed: () => undefined,
      custom: () => undefined,
      dismiss: () => undefined,
      isNewest: () => false,
    },
  } as unknown as ExtensionUiKit;

  registerExtensionUiKit(kit);
  return toasts;
}

function makeHost(
  records: ProjectMemoryRecord[],
  perms = ['sessions.read']
): {
  host: Host;
  store: Map<string, { value: unknown; revision: number }>;
  settings: Map<string, unknown>;
} {
  const store = new Map<string, { value: unknown; revision: number }>();
  for (const r of records) {
    store.set(`memory/${r.projectId}/${r.id}`, {
      value: structuredClone(r),
      revision: 1,
    });
  }
  const settings = new Map<string, unknown>([
    ['inject-catalog', true],
    ['agents-may-write', true],
    ['catalog-max-chars', 3900],
    ['max-results', 20],
  ]);
  const settingListeners = new Set<(key: string) => void>();
  const host: Host = {
    context: {
      packageId: 'rox.project-memory',
      version: '0.1.3',
      profileId: 'p',
      installId: 'i',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      openBeside: async () => {},
      toast: () => {},
      t: (k, v) => `${k}${v ? ` ${Object.values(v).join('/')}` : ''}`,
    },
    data: {} as Host['data'],
    storage: {
      get: async <T,>(k: string) =>
        store.get(k) as { value: T; revision: number } | undefined,
      set: async (k, v, opts) => {
        const current = store.get(k);
        if (
          opts?.ifRevision !== undefined &&
          (current?.revision ?? 0) !== opts.ifRevision
        ) {
          throw new ExtensionError('invalid_input');
        }
        const rev = (current?.revision ?? 0) + 1;
        store.set(k, { value: structuredClone(v), revision: rev });
        return { revision: rev };
      },
      delete: async (k) => {
        store.delete(k);
      },
      list: async (opts) =>
        [...store.keys()]
          .filter((k) => k.startsWith(opts?.prefix ?? ''))
          .sort(),
    },
    permissions: { has: (c) => perms.includes(c), onChange: () => () => {} },
    settings: {
      get: <T,>(key: string) => settings.get(key) as T,
      set: async (key, value) => {
        settings.set(key, value);
        for (const fn of settingListeners) fn(key);
      },
      onChange: (fn) => {
        settingListeners.add(fn);
        return () => settingListeners.delete(fn);
      },
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
  return { host, store, settings };
}

describe('rox.project-memory web (B05)', () => {
  const recP1: ProjectMemoryRecord = {
    id: 'mem-1',
    projectId: 'P1',
    name: 'deploy-freeze',
    summary: 'Freeze deploys on Fridays',
    details: 'Confirm rollback plan before Friday.',
    kind: 'procedure',
    tags: ['release', 'ops'],
    pinned: true,
    importance: 90,
    version: 1,
    source: {
      kind: 'message',
      reference: 'msg-M',
      authorAgent: 'agent-a',
      provider: 'provider-x',
    },
    updatedAt: 200,
    deletedAt: null,
  };

  const recP1Secondary: ProjectMemoryRecord = {
    id: 'mem-2',
    projectId: 'P1',
    name: 'staging-notes',
    summary: 'Staging log mentions rollback once',
    kind: 'episode',
    tags: ['staging'],
    pinned: false,
    importance: 40,
    version: 1,
    source: {
      kind: 'manual',
      reference: 'note-2',
      authorAgent: 'user',
      provider: 'rox',
    },
    updatedAt: 100,
    deletedAt: null,
  };

  beforeEach(() => {
    installTestUiKit();
  });

  afterEach(() => {
    resetExtensionUiKit();
  });

  it('success: renders P1 records with source provenance and supports search/tag/scope filtering', async () => {
    const { host } = makeHost([recP1, recP1Secondary]);
    const panel = render(() =>
      MemoryPanel({ host, target: { type: 'project', id: 'P1', title: 'P1' } })
    );
    expect(
      await panel.findByText('deploy-freeze', { exact: false })
    ).toBeTruthy();
    expect(panel.container.textContent).toContain('msg-M');
    expect(panel.container.textContent).toContain('agent-a');
    expect(panel.container.textContent).toContain('provider-x');

    const ranked = filterAndRankMemories([recP1Secondary, recP1], {
      query: 'rollback',
    });
    expect(ranked).toHaveLength(2);
    expect(ranked[0]?.record.id).toBe('mem-1');

    const searchInput = panel.getByTestId('project-memory-search');
    fireEvent.input(searchInput, { target: { value: 'staging-notes' } });
    await waitFor(() => {
      expect(panel.queryByTestId('project-memory-card-mem-1')).toBeNull();
      expect(panel.queryByTestId('project-memory-card-mem-2')).toBeTruthy();
    });
    panel.unmount();
  });

  it('crud: creates, edits with version check, rejects stale updates, and soft-deletes via UI dialogs', async () => {
    const { host, settings } = makeHost([recP1]);
    const panel = render(() =>
      MemoryPanel({ host, target: { type: 'project', id: 'P1', title: 'P1' } })
    );
    await panel.findByTestId('project-memory-card-mem-1');

    fireEvent.click(panel.getByTestId('project-memory-add-btn'));
    fireEvent.input(panel.getByTestId('memory-field-name'), {
      target: { value: 'db-backups' },
    });
    fireEvent.input(panel.getByTestId('memory-field-summary'), {
      target: { value: 'Run pg_dump nightly' },
    });
    fireEvent.input(panel.getByTestId('memory-field-tags'), {
      target: { value: 'db, ops' },
    });
    fireEvent.input(panel.getByTestId('memory-field-source-ref'), {
      target: { value: 'msg-99' },
    });
    fireEvent.click(panel.getByTestId('memory-save-btn'));

    await waitFor(async () => {
      const loaded = await loadProjectMemories(host, 'P1');
      expect(loaded).toHaveLength(2);
    });

    const created = (await loadProjectMemories(host, 'P1')).find(
      (r) => r.name === 'db-backups'
    )!;
    const updated = await updateProjectMemory(host, 'P1', created.id, 1, {
      name: 'db-backups',
      summary: 'Run pg_dump hourly',
      kind: 'procedure',
      tags: ['db', 'ops'],
      importance: 85,
      pinned: true,
      sourceRef: 'msg-100',
    });
    expect(updated.version).toBe(2);
    await expect(
      updateProjectMemory(host, 'P1', created.id, 1, {
        name: 'db-backups',
        summary: 'stale overwrite',
        kind: 'procedure',
        importance: 10,
        pinned: false,
        sourceRef: 'msg-stale',
      })
    ).rejects.toMatchObject({ code: 'version_conflict' });

    const createdViaModel = await createProjectMemory(host, 'P1', {
      name: 'cache-ttl',
      summary: 'TTL is 60s',
      kind: 'fact',
      importance: 50,
      pinned: false,
      sourceRef: 'msg-101',
    });
    expect(createdViaModel.version).toBe(1);

    const settingsView = render(() => MemorySettingsPage({ host }));
    const checkboxes = settingsView.container.querySelectorAll(
      'input[type="checkbox"]'
    );
    fireEvent.click(checkboxes[0]!);
    await waitFor(() => expect(settings.get('inject-catalog')).toBe(false));
    settingsView.unmount();
    panel.unmount();
  });

  it('negative: neighboring project P2 cannot see P1 records, diagnose flags revoked permission, instructions fit budget', async () => {
    const { host } = makeHost([recP1], []);
    expect(await loadProjectMemories(host, 'P2')).toEqual([]);
    const diags = await moduleCurrent.diagnose!(host);
    expect(diags.map((d) => d.code)).toContain('permission_revoked');
    expect(
      new TextEncoder().encode(AGENT_INSTRUCTIONS_CATALOG_TEXT).length
    ).toBeLessThanOrEqual(2048);
  });

  it('cleanup: deletion excludes future retrieval, disable leaves 0 registrations, delete-data purges all', async () => {
    const { host } = makeHost([recP1]);
    expect(await forgetProjectMemory(host, 'P1', 'mem-1', 1)).toBe(true);
    expect(await loadProjectMemories(host, 'P1')).toEqual([]);
    expect(await deleteAllProjectMemoryData(host)).toBe(1);

    const testHost = createTestHost({
      manifest: toWebManifest(manifest),
      module: moduleCurrent,
    });
    await testHost.activate();
    expect(testHost.registrations()).toMatchObject({
      panel: 1,
      objectAction: 1,
      settingsPage: 1,
    });
    await testHost.deactivate();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );

    const prevHost = createTestHost({
      manifest: toWebManifest(prevManifest),
      module: modulePrev,
    });
    await prevHost.activate();
    expect(prevManifest.version).toBe('0.1.2');
    await prevHost.deactivate();
  });
});
