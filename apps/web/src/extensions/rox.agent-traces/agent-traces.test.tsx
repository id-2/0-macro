import type { ExtensionManifest, Host } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { fireEvent, render } from '@solidjs/testing-library';
import { For } from 'solid-js';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { findSlowestCall, type Phase, turnStats } from './core/breakdown';
import { toOtlp, turnSnapshotHtml } from './core/export';
import { REDACTED } from './core/redact';
import {
  cacheSessionTotals,
  deletePackageData,
  getSessionTurns,
  refreshSessionTraces,
  setSessionTurns,
  subscribeTraceRefresh,
  traceListenerCount,
} from './core/store';
import { buildTurnsFromFrames, type JournalFrame } from './core/trace';
import moduleCurrent from './index';
import modulePrevious from './previous/index';
import previousManifestJson from './previous/rox-extension.json';
import manifestJson from './rox-extension.json';
import { TracePanel, TracesOverviewPanel } from './views';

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
  const SelectStub = Object.assign(pass, {
    Trigger: (p: { children?: unknown; 'aria-label'?: string }) => (
      <div aria-label={p['aria-label']}>{p.children as never}</div>
    ),
    Value: () => null,
    Icon: () => null,
    Content: pass,
    Listbox: () => null,
    Item: pass,
    ItemLabel: pass,
    ItemIndicator: () => null,
  });
  const kit: Partial<ExtensionUiKit> = {
    Card: CardStub,
    Panel: PanelStub,
    Surface: pass,
    Badge: pass,
    CountBadge: (p: { count: number }) => <span>{p.count}</span>,
    ProgressRing: () => <svg data-stub="progress-ring" aria-hidden="true" />,
    ProgressPill: (p: { label: string; 'data-testid'?: string }) => (
      <span data-testid={p['data-testid']}>{p.label}</span>
    ),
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
      'aria-label'?: string;
      'data-testid'?: string;
      onInput?: (e: InputEvent) => void;
    }) => (
      <input
        value={p.value ?? ''}
        placeholder={p.placeholder}
        aria-label={p['aria-label']}
        data-testid={p['data-testid']}
        onInput={p.onInput}
      />
    ),
    Select: SelectStub,
    Tabs: (p: {
      options: readonly { value: string; label: string }[];
      onChange: (value: string) => void;
      'aria-label'?: string;
    }) => (
      <div role="tablist" aria-label={p['aria-label']}>
        <For each={p.options}>
          {(opt) => (
            <button
              type="button"
              role="tab"
              onClick={() => p.onChange(opt.value)}
            >
              {opt.label}
            </button>
          )}
        </For>
      </div>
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
    QueryChart: (p: { data: { title: string; mark: string } }) => (
      <figure data-testid="sdk-query-chart" data-mark={p.data.mark}>
        {p.data.title}
      </figure>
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

const PHASE_LABELS: Record<Phase, string> = {
  waiting: 'Waiting on you',
  startup: 'Starting',
  compaction: 'Compaction',
  tools: 'Tools',
  subagents: 'Subagents',
  writing: 'Writing',
  thinking: 'Thinking',
  model: 'Model',
};

function overlappingFixture(withSecret: boolean): JournalFrame[] {
  const bCmd = withSecret
    ? 'TOKEN=rox_test_secret_123 cargo test --all'
    : 'cargo test --all';
  const bOut = withSecret
    ? 'running with rox_test_secret_123 finished'
    : 'all tests ok';
  return [
    {
      entryId: 'p1',
      at: '2026-12-11T00:00:00.000Z',
      turn: 1,
      kind: 'user_prompt',
      text: withSecret
        ? 'Use key rox_test_secret_123 to run checks'
        : 'Run checks',
    },
    {
      entryId: 'a1',
      at: '2026-12-11T00:00:00.000Z',
      turn: 1,
      kind: 'tool_call',
      toolCallId: 'A',
      toolName: 'shell',
      toolKind: 'command',
      text: 'git status',
    },
    {
      entryId: 'b1',
      at: '2026-12-11T00:00:02.000Z',
      turn: 1,
      kind: 'tool_call',
      toolCallId: 'B',
      toolName: 'shell',
      toolKind: 'command',
      text: bCmd,
    },
    {
      entryId: 'c1',
      at: '2026-12-11T00:00:05.000Z',
      turn: 1,
      kind: 'tool_call',
      toolCallId: 'C',
      toolName: 'read_file',
      toolKind: 'read',
      text: 'src/main.rs',
    },
    {
      entryId: 'a2',
      at: '2026-12-11T00:00:10.000Z',
      turn: 1,
      kind: 'tool_result',
      toolCallId: 'A',
      toolName: 'shell',
      status: 'completed',
    },
    {
      entryId: 'c2',
      at: '2026-12-11T00:00:12.000Z',
      turn: 1,
      kind: 'tool_result',
      toolCallId: 'C',
      toolName: 'read_file',
      status: 'completed',
    },
    {
      entryId: 'b2',
      at: '2026-12-11T00:00:30.000Z',
      turn: 1,
      kind: 'tool_result',
      toolCallId: 'B',
      toolName: 'shell',
      status: 'completed',
      text: bOut,
    },
  ];
}

describe('B13 rox.agent-traces', () => {
  // (a) Acceptance success test: longest of three overlapping calls (A 0-10s, B 2-30s, C 5-12s)
  it('finds slowest overlapping call B (28s) and computes Tools phase union as 30s without double counting', () => {
    const turns = buildTurnsFromFrames(overlappingFixture(false));
    expect(turns).toHaveLength(1);
    const turn = turns[0]!;
    const now = Date.parse('2026-12-11T00:00:30.000Z');

    expect(turn.spans).toHaveLength(3);
    const durations = Object.fromEntries(
      turn.spans.map((s) => [s.id, (s.end ?? now) - s.start])
    );
    expect(durations).toEqual({ A: 10_000, B: 28_000, C: 7_000 });

    const slowest = findSlowestCall(turn, now);
    expect(slowest?.span.id).toBe('B');
    expect(slowest?.durationMs).toBe(28_000);

    const stats = turnStats(turn, now);
    expect(stats.phases.tools).toBe(30_000);
    expect(stats.toolCalls).toBe(3);
  });

  // (b) Negative test: test secret scrubbed in UI, OTLP JSON, and HTML export; revoked permission handled
  it('scrubs test secret in UI DOM, OTLP JSON, and HTML export while preserving span count and durations', async () => {
    const turns = buildTurnsFromFrames(overlappingFixture(true));
    const turn = turns[0]!;
    const now = Date.parse('2026-12-11T00:00:30.000Z');

    const otlp = toOtlp(
      {
        id: 's-1',
        title: 'Session with rox_test_secret_123',
        projectId: null,
        providerId: null,
      },
      [turn],
      now,
      '0.1.1',
      { includeArguments: true }
    );
    const otlpJson = JSON.stringify(otlp);
    expect(otlpJson).not.toContain('rox_test_secret_123');
    expect(otlpJson).toContain(REDACTED);

    const html = turnSnapshotHtml(
      { title: 'Session with rox_test_secret_123' },
      turn,
      now,
      now,
      PHASE_LABELS
    );
    expect(html).not.toContain('rox_test_secret_123');
    expect(html).toContain(REDACTED);

    // Span count and durations unchanged after scrubbing.
    expect(turn.spans).toHaveLength(3);
    expect(findSlowestCall(turn, now)?.durationMs).toBe(28_000);

    // UI DOM must never contain the test secret either.
    setSessionTurns('s-1', turns);
    const uiHost = {
      context: {
        packageId: 'rox.agent-traces',
        version: '0.1.1',
        profileId: 'p',
        installId: 'i',
        locale: 'en',
        signal: new AbortController().signal,
      },
      ui: {
        open: async () => {},
        openBeside: async () => {},
        toast: () => {},
        t: (k: string) => k,
      },
      data: {} as Host['data'],
      storage: {
        get: async () => undefined,
        set: async () => ({ revision: 1 }),
        delete: async () => {},
        list: async () => [],
      },
      permissions: {
        has: (c: string) => c === 'sessions.read',
        onChange: () => () => {},
      },
      settings: {
        get: (k: string) =>
          (k === 'export-includes-arguments' ? true : '') as never,
        set: async () => {},
        onChange: () => () => {},
      },
      log: { info: () => {}, warn: () => {}, error: () => {} },
    } as Host;

    const view = render(() =>
      TracePanel({
        host: uiHost,
        target: { type: 'agent-session', id: 's-1', title: 'Session' },
      })
    );
    expect(view.container.textContent).not.toContain('rox_test_secret_123');
    expect(view.container.textContent).toContain(REDACTED);
    expect(view.getByTestId('agent-traces-slowest').textContent).toContain(
      '28s'
    );

    fireEvent.click(view.getByTestId('agent-traces-export-otlp'));
    expect(
      view.getByTestId('agent-traces-export-preview').textContent
    ).not.toContain('rox_test_secret_123');
    view.unmount();

    // Diagnose flags revoked sessions.read and auto-export without network.connect.
    const problems = await moduleCurrent.diagnose?.({
      permissions: { has: () => false, onChange: () => () => {} },
      settings: {
        get: (k: string) =>
          k === 'auto-export'
            ? true
            : k === 'otlp-endpoint'
              ? 'https://otel.opentelemetry.local/v1/traces'
              : '',
        set: async () => {},
        onChange: () => () => {},
      },
    } as never);
    expect(problems?.map((p) => p.code)).toEqual([
      'permission_revoked',
      'permission_denied',
    ]);
  });

  // (c) Cleanup test: disable -> 0 registrations & 0 listeners -> re-enable -> delete-data clears cache -> 0.1.0 rollback
  it('cleans up registrations and listeners on disable, preserves data across re-enable, clears on delete-data, and supports 0.1.0 rollback', async () => {
    const testHost = createTestHost({
      manifest: webManifest,
      module: moduleCurrent,
    });
    await testHost.activate();
    expect(testHost.registrations().panel).toBe(2);
    expect(testHost.registrations().eventHandler).toBe(1);

    const dispose = subscribeTraceRefresh(() => {});
    expect(traceListenerCount()).toBe(1);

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

    await cacheSessionTotals(
      storageHost,
      's-1',
      buildTurnsFromFrames(overlappingFixture(false)),
      30_000
    );
    expect(fakeStore.has('cache/s-1')).toBe(true);

    // Disable: 0 registrations, 0 listeners, cache intact until delete-data.
    await testHost.deactivate();
    dispose();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(traceListenerCount()).toBe(0);
    expect(
      await testHost.emit({
        name: 'session.updated',
        payload: { sessionId: 's-1' },
      })
    ).toBe(0);
    expect(fakeStore.has('cache/s-1')).toBe(true);

    // Re-enable works cleanly.
    await testHost.activate();
    expect(testHost.registrations().panel).toBe(2);
    await testHost.deactivate();

    // Explicit delete-data removes cached totals.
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

  it('hydrates turns from host.data.sessions.journal via refreshSessionTraces', async () => {
    const journalHost = {
      context: {
        packageId: 'rox.agent-traces',
        version: '0.1.1',
        profileId: 'p',
        installId: 'i',
        locale: 'ru',
        signal: new AbortController().signal,
      },
      permissions: { has: () => true, onChange: () => () => {} },
      data: {
        sessions: {
          journal: async () => [
            {
              entryId: 'j1',
              at: '2026-12-12T10:00:00.000Z',
              turn: 1,
              kind: 'user_prompt',
              text: 'Привет',
            },
            {
              entryId: 'j2',
              at: '2026-12-12T10:00:02.000Z',
              turn: 1,
              kind: 'tool_call',
              toolCallId: 'tc1',
              toolName: 'run_code',
              toolKind: 'command',
              text: '1+1',
            },
            {
              entryId: 'j3',
              at: '2026-12-12T10:00:03.000Z',
              turn: 1,
              kind: 'tool_result',
              toolCallId: 'tc1',
              toolName: 'run_code',
              status: 'completed',
              text: '2',
            },
          ],
        },
      },
    } as unknown as Host;

    const turns = await refreshSessionTraces(journalHost, 's-hydrate');
    expect(turns).toHaveLength(1);
    expect(getSessionTurns('s-hydrate')).toHaveLength(1);
    expect(turns[0]?.spans.some((s) => s.name.includes('run_code'))).toBe(true);
  });

  it('renders waterfall SVG, phase QueryChart, and multi-session overview panel', async () => {
    const turns = buildTurnsFromFrames(overlappingFixture(false));
    setSessionTurns('s-wf', turns);
    const opened: string[] = [];
    const uiHost = {
      context: {
        packageId: 'rox.agent-traces',
        version: '0.1.3',
        profileId: 'p',
        installId: 'i',
        locale: 'en',
        signal: new AbortController().signal,
      },
      ui: {
        open: async (_panel: string, target?: { id: string }) => {
          if (target) opened.push(target.id);
        },
        openBeside: async () => {},
        toast: () => {},
        t: (k: string) => k,
      },
      data: {} as Host['data'],
      storage: {
        get: async () => undefined,
        set: async () => ({ revision: 1 }),
        delete: async () => {},
        list: async () => [],
      },
      permissions: { has: () => true, onChange: () => () => {} },
      settings: {
        get: () => '' as never,
        set: async () => {},
        onChange: () => () => {},
      },
      log: { info: () => {}, warn: () => {}, error: () => {} },
    } as Host;

    const panel = render(() =>
      TracePanel({
        host: uiHost,
        target: { type: 'agent-session', id: 's-wf', title: 'WF' },
      })
    );
    expect(
      panel
        .getByTestId('agent-traces-waterfall')
        .querySelectorAll('g[data-waterfall-span]')
    ).toHaveLength(3);
    expect(panel.getByTestId('sdk-query-chart').getAttribute('data-mark')).toBe(
      'bar'
    );
    panel.unmount();

    const overview = render(() => TracesOverviewPanel({ host: uiHost }));
    expect(overview.container.textContent).toContain('s-wf');
    overview.unmount();
  });
});
