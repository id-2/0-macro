import type {
  ExtensionManifest,
  Host,
  SessionSnapshot,
} from '@rox-one/extension-sdk';
import { createTestHost, ExtensionError } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { fireEvent, render } from '@solidjs/testing-library';
import { Show } from 'solid-js';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { buildDiagnosticsExport } from './core/export';
import {
  buildSessionInspection,
  filterEvents,
  loadAccessibleInspection,
  locateFailure,
  type RawSessionEvent,
} from './core/model';
import { HIDDEN_TOKEN } from './core/redact';
import {
  deletePackageData,
  INSPECTOR_PREFS_KEY,
  inspectorListenerCount,
  saveInspectorPreferences,
  setEphemeralSessionLog,
  subscribeInspectorRefresh,
} from './core/store';
import moduleCurrent from './index';
import modulePrevious from './previous/index';
import previousManifestJson from './previous/rox-extension.json';
import manifestJson from './rox-extension.json';
import { InspectorPanel } from './views';

function installTestUiKit() {
  const pass = (p: { children?: unknown; [k: string]: unknown }) => (
    <div data-testid={p['data-testid'] as string | undefined}>
      {p.children as never}
    </div>
  );
  const CardStub = Object.assign(pass, {
    Header: pass,
    Body: pass,
    Footer: pass,
    Title: pass,
    Description: pass,
  });
  const PanelStub = Object.assign(pass, {
    Header: pass,
    Toolbar: pass,
    Body: pass,
    Footer: pass,
  });
  const SplitStub = Object.assign(pass, { Body: pass });
  const DialogStub = Object.assign(
    (p: { open?: boolean; children?: unknown }) => (
      <Show when={p.open}>
        <div role="dialog">{p.children as never}</div>
      </Show>
    ),
    {
      Title: pass,
      Description: pass,
      Footer: pass,
      CloseButton: () => null,
    }
  );
  const SelectStub = Object.assign(pass, {
    Trigger: (p: { children?: unknown }) => <div>{p.children as never}</div>,
    Value: () => null,
    Icon: () => null,
    Content: pass,
    Listbox: () => null,
    Item: pass,
    ItemLabel: pass,
    ItemIndicator: () => null,
  });
  const TabSelectorStub = Object.assign(pass, {
    Root: (p: {
      value?: string;
      onChange?: (next: string) => void;
      children?: unknown;
    }) => (
      <div
        data-tab-root={p.value}
        onClick={(e) => {
          const btn = (e.target as HTMLElement | null)?.closest(
            '[data-tab-value]'
          );
          const val = btn?.getAttribute('data-tab-value');
          if (val) p.onChange?.(val);
        }}
      >
        {p.children as never}
      </div>
    ),
    List: (p: { children?: unknown; 'aria-label'?: string }) => (
      <div role="tablist" aria-label={p['aria-label']}>
        {p.children as never}
      </div>
    ),
    Tab: (p: {
      value: string;
      children?: unknown;
      'data-testid'?: string;
      'aria-label'?: string;
    }) => (
      <button
        type="button"
        role="tab"
        data-tab-value={p.value}
        data-testid={p['data-testid']}
        aria-label={p['aria-label']}
      >
        {p.children as never}
      </button>
    ),
    Panel: pass,
  });
  const kit: Partial<ExtensionUiKit> = {
    Card: CardStub,
    Panel: PanelStub,
    SplitPanel: SplitStub,
    Dialog: DialogStub,
    TabSelector: TabSelectorStub,
    Select: SelectStub,
    Badge: pass,
    CountBadge: (p: { count: number }) => <span>{p.count}</span>,
    EmptyStatePanel: (p: { title?: string; description?: string }) => (
      <div>
        <span>{p.title}</span>
        <span>{p.description}</span>
      </div>
    ),
    Button: (p: {
      children?: unknown;
      onClick?: () => void;
      disabled?: boolean;
      'data-testid'?: string;
      'aria-label'?: string;
    }) => (
      <button
        type="button"
        data-testid={p['data-testid']}
        aria-label={p['aria-label']}
        disabled={p.disabled}
        onClick={p.onClick}
      >
        {p.children as never}
      </button>
    ),
    Input: (p: {
      value?: string;
      placeholder?: string;
      'data-testid'?: string;
      'aria-label'?: string;
      onInput?: (e: InputEvent) => void;
    }) => (
      <input
        value={p.value ?? ''}
        placeholder={p.placeholder}
        data-testid={p['data-testid']}
        aria-label={p['aria-label']}
        onInput={p.onInput}
      />
    ),
    ToggleSwitch: (p: {
      label?: string;
      checked?: boolean;
      onChange?: (checked: boolean) => void;
    }) => (
      <button
        type="button"
        role="switch"
        aria-checked={Boolean(p.checked)}
        onClick={() => p.onChange?.(!p.checked)}
      >
        {p.label}
      </button>
    ),
  };
  registerExtensionUiKit(kit as ExtensionUiKit);
}

beforeAll(installTestUiKit);
afterAll(() => resetExtensionUiKit());

const manifest = manifestJson as unknown as ExtensionManifest;
const previousManifest = previousManifestJson as unknown as ExtensionManifest;

const toWebManifest = (full: ExtensionManifest): ExtensionManifest => ({
  ...full,
  contributions: full.contributions.filter(
    (c) =>
      c.kind !== 'agentTool' &&
      c.kind !== 'backgroundTask' &&
      c.kind !== 'executorAdapter' &&
      !(c.kind === 'eventHandler' && c.runsOn === 'server')
  ),
});

const webManifest = toWebManifest(manifest);
const previousWebManifest = toWebManifest(previousManifest);

function threeTurnFixture(): RawSessionEvent[] {
  return [
    {
      eventId: 'ev-1',
      turn: 1,
      step: 1,
      type: 'model_response',
      at: '2026-12-11T00:00:01Z',
      status: 'ok',
      summary: 'Initial reasoning',
      durationMs: 250,
      modelTimeMs: 250,
      firstTokenMs: 110,
      inputTokens: 1000,
      outputTokens: 200,
      cachedTokens: 400,
    },
    {
      eventId: 'ev-2',
      turn: 2,
      step: 2,
      type: 'tool_call',
      at: '2026-12-11T00:00:05Z',
      toolName: 'fetch_api',
      status: 'failed',
      summary: 'request arg=SECRET-MARKER-123',
      error: 'HTTP 502 with token SECRET-MARKER-123',
      durationMs: 420,
      modelTimeMs: 80,
      toolTimeMs: 420,
      firstTokenMs: 90,
      inputTokens: 900,
      outputTokens: 120,
      cachedTokens: 300,
      rawInput: { secret: 'SECRET-MARKER-123' },
      headers: { Authorization: 'Bearer SECRET-MARKER-123' },
      _meta: { vendorSecret: 'SECRET-MARKER-123' },
    },
    {
      eventId: 'ev-3',
      turn: 3,
      step: 1,
      type: 'model_response',
      at: '2026-12-11T00:00:09Z',
      status: 'ok',
      summary: 'Fallback complete',
      durationMs: 180,
      modelTimeMs: 180,
      firstTokenMs: 75,
      inputTokens: 600,
      outputTokens: 100,
      cachedTokens: 300,
    },
  ];
}

function makeUiHost(accessibleIds: string[], permitted = true): Host {
  return {
    context: {
      packageId: 'rox.agent-session-inspector',
      version: '0.1.1',
      profileId: 'profile-1',
      installId: 'install-1',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      openBeside: async () => {},
      toast: () => {},
      t: (key: string, values?: Record<string, string | number>) =>
        values ? `${key}:${Object.values(values).join('/')}` : key,
    },
    data: {
      sessions: {
        get: async (id: string): Promise<SessionSnapshot> => {
          if (!accessibleIds.includes(id))
            throw new ExtensionError('forbidden');
          return {
            ref: { type: 'agent-session', id, title: id },
            status: 'completed',
          };
        },
      },
    } as unknown as Host['data'],
    storage: {
      get: async () => undefined,
      set: async () => ({ revision: 1 }),
      delete: async () => {},
      list: async () => [],
    },
    permissions: { has: () => permitted, onChange: () => () => {} },
    settings: {
      get: (k: string) => (k === 'default-view' ? 'events' : '') as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('D13 rox.agent-session-inspector', () => {
  // (a) Acceptance success test: 3 turns, turn 2 failed tool call, filter by 'tool', show error & ancestry, 3 stat rows
  it('filters by type tool, locates turn 2 failure with ancestry, and shows 3 turn rows in statistics', async () => {
    const inspection = buildSessionInspection('s-1', threeTurnFixture());
    expect(inspection.statistics.turns).toHaveLength(3);

    const toolRows = filterEvents(inspection.events, 'tool');
    expect(toolRows).toHaveLength(1);
    expect(toolRows[0]?.turn).toBe(2);
    expect(toolRows[0]?.step).toBe(2);

    const failure = locateFailure(inspection.events, 'tool');
    expect(failure?.turn).toBe(2);
    expect(failure?.step).toBe(2);
    expect(failure?.error).toContain('HTTP 502');

    // UI flow: render panel, click Locate failure, switch to Statistics tab.
    setEphemeralSessionLog('s-1', threeTurnFixture());
    const host = makeUiHost(['s-1']);
    const view = render(() =>
      InspectorPanel({
        host,
        target: { type: 'agent-session', id: 's-1', title: 'Session 1' },
      })
    );
    await view.findByTestId('inspector-event-list');

    fireEvent.click(view.getByTestId('inspector-locate-failure'));
    const detail = await view.findByTestId('inspector-event-detail');
    expect(detail.textContent).toContain('ui_ancestry:2/2');
    expect(view.getByTestId('inspector-selected-error').textContent).toContain(
      'HTTP 502'
    );

    fireEvent.click(view.getByTestId('inspector-tab-statistics'));
    const statsView = await view.findByTestId('inspector-statistics-view');
    expect(statsView.querySelectorAll('tbody tr')).toHaveLength(3);
    view.unmount();
  });

  // (b) Negative test: SECRET-MARKER-123 hidden in DOM and export bytes; foreign session returns forbidden & 0 events
  it('hides SECRET-MARKER-123 in UI DOM and export bytes, and blocks foreign session with 0 events', async () => {
    setEphemeralSessionLog('s-1', threeTurnFixture());
    setEphemeralSessionLog('s-foreign', threeTurnFixture());

    const host = makeUiHost(['s-1']);
    const view = render(() =>
      InspectorPanel({
        host,
        target: { type: 'agent-session', id: 's-1', title: 'Session 1' },
      })
    );
    await view.findByTestId('inspector-event-list');
    fireEvent.click(view.getByTestId('inspector-locate-failure'));
    fireEvent.click(view.getByTestId('inspector-export-btn'));

    // Marker absent from DOM and from export preview.
    expect(view.container.textContent).not.toContain('SECRET-MARKER-123');
    expect(view.container.textContent).toContain(HIDDEN_TOKEN);
    const preview = await view.findByTestId('inspector-export-preview');
    expect(preview.textContent).not.toContain('SECRET-MARKER-123');
    view.unmount();

    // Direct export bytes check.
    const inspection = buildSessionInspection('s-1', threeTurnFixture());
    const exportBytes = buildDiagnosticsExport(
      inspection,
      '2026-12-11T00:01:00Z'
    );
    expect(exportBytes).not.toContain('SECRET-MARKER-123');
    expect(exportBytes).toContain(HIDDEN_TOKEN);

    // Foreign session returns forbidden and 0 events without reading the log.
    let fetchedForeign = false;
    const foreignRes = await loadAccessibleInspection(
      host,
      's-foreign',
      async () => {
        fetchedForeign = true;
        return threeTurnFixture();
      }
    );
    expect(foreignRes).toEqual({ ok: false, code: 'forbidden', events: [] });
    expect(fetchedForeign).toBe(false);

    // Diagnose reports permission_revoked when sessions.read is revoked.
    const problems = await moduleCurrent.diagnose?.(makeUiHost(['s-1'], false));
    expect(problems?.map((p) => p.code)).toEqual(['permission_revoked']);
  });

  // (c) Cleanup test: disable -> 0 registrations & 0 listeners -> user prefs preserved -> re-enable -> delete-data clears -> 0.1.0 rollback
  it('cleans up registrations and listeners on disable, preserves prefs until delete-data, and supports 0.1.0 rollback', async () => {
    const testHost = createTestHost({
      manifest: webManifest,
      module: moduleCurrent,
    });
    await testHost.activate();
    expect(testHost.registrations().panel).toBe(1);
    expect(testHost.registrations().eventHandler).toBe(1);

    const dispose = subscribeInspectorRefresh(() => {});
    expect(inspectorListenerCount()).toBe(1);

    const fakeStore = new Map<string, unknown>();
    const storageHost = {
      storage: {
        get: async (k: string) =>
          fakeStore.has(k)
            ? { value: fakeStore.get(k), revision: 1 }
            : undefined,
        set: async (k: string, v: unknown) => {
          fakeStore.set(k, v);
          return { revision: 1 };
        },
        delete: async (k: string) => {
          fakeStore.delete(k);
        },
        list: async ({ prefix = '' } = {}) =>
          [...fakeStore.keys()].filter((k) => k.startsWith(prefix)),
      },
    } as never;

    await saveInspectorPreferences(storageHost, {
      view: 'statistics',
      typeFilter: 'tool',
    });
    expect(fakeStore.has(INSPECTOR_PREFS_KEY)).toBe(true);

    // Disable: 0 registrations, 0 listeners, no log deleted, user prefs preserved.
    await testHost.deactivate();
    dispose();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(inspectorListenerCount()).toBe(0);
    expect(
      await testHost.emit({
        name: 'session.updated',
        payload: { sessionId: 's-1' },
      })
    ).toBe(0);
    expect(fakeStore.has(INSPECTOR_PREFS_KEY)).toBe(true);

    // Re-enable works cleanly.
    await testHost.activate();
    expect(testHost.registrations().panel).toBe(1);
    await testHost.deactivate();

    // Explicit delete-data clears UI preferences.
    expect(await deletePackageData(storageHost)).toBe(1);
    expect(fakeStore.size).toBe(0);

    // Previous 0.1.0 release activates and deactivates cleanly.
    const rollbackHost = createTestHost({
      manifest: previousWebManifest,
      module: modulePrevious,
    });
    await rollbackHost.activate();
    expect(rollbackHost.registrations().panel).toBe(1);
    await rollbackHost.deactivate();
    expect(
      Object.values(rollbackHost.registrations()).every((n) => n === 0)
    ).toBe(true);
  });

  it('filters by search query/status and opens expanded sanitized payload dialog', async () => {
    const inspection = buildSessionInspection('s-1', threeTurnFixture());
    expect(
      filterEvents(inspection.events, '', false, { query: 'fetch_api' })
    ).toHaveLength(1);
    expect(
      filterEvents(inspection.events, '', false, { status: 'failed' })
    ).toHaveLength(1);

    setEphemeralSessionLog('s-dlg', threeTurnFixture());
    const host = makeUiHost(['s-dlg']);
    const view = render(() =>
      InspectorPanel({
        host,
        target: { type: 'agent-session', id: 's-dlg', title: 'Dialog test' },
      })
    );
    await view.findByTestId('inspector-event-list');
    fireEvent.click(view.getByTestId('inspector-locate-failure'));
    fireEvent.click(await view.findByTestId('inspector-expand-payload'));
    const modal = await view.findByTestId('inspector-payload-dialog-content');
    expect(modal.textContent).not.toContain('SECRET-MARKER-123');
    expect(modal.textContent).toContain(HIDDEN_TOKEN);
    view.unmount();
  });
});
