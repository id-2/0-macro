import type {
  Capability,
  ExtensionManifest,
  Host,
} from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { For, type JSX, Show } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import mod from './index';
import {
  buildUtilizationChartData,
  classifyHostHealth,
  FLEET_SNAPSHOT_KEY,
  type FleetHostSnapshot,
  isAllowlistedFixId,
  summarizeFleet,
} from './model';
import manifest from './rox-extension.json';
import { FleetPanel, FleetStatus } from './views';

function makeTestKit(): ExtensionUiKit {
  const box = (props: {
    children?: JSX.Element;
    class?: string;
    'data-testid'?: string;
    'aria-label'?: string;
  }) => (
    <div
      class={props.class}
      data-testid={props['data-testid']}
      aria-label={props['aria-label']}
    >
      {props.children}
    </div>
  );
  const Panel = Object.assign(box, { Header: box, Toolbar: box, Body: box });
  const Card = Object.assign(box, { Header: box, Title: box, Body: box });
  return {
    Card,
    Panel,
    Surface: box,
    Button: (props: {
      children?: JSX.Element;
      disabled?: boolean;
      'data-testid'?: string;
      onClick?: () => void;
    }) => (
      <button
        type="button"
        disabled={props.disabled}
        data-testid={props['data-testid']}
        onClick={() => props.onClick?.()}
      >
        {props.children}
      </button>
    ),
    ButtonGroup: box,
    Input: box,
    InputGroup: box,
    TextField: box,
    Select: box,
    Checkbox: box,
    ToggleSwitch: box,
    Slider: box,
    Tabs: (props: {
      options?: Array<{ value: string; label: string }>;
      onChange?: (val: string) => void;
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
    ),
    TabSelector: box,
    Dialog: box,
    ConfirmDialog: (props: {
      open?: boolean;
      title?: string;
      body?: string;
      confirmLabel?: string;
      cancelLabel?: string;
      onConfirm?: () => void;
      onOpenChange?: (open: boolean) => void;
    }) => (
      <Show when={props.open}>
        <div role="dialog" aria-label={props.title}>
          <p>{props.body}</p>
          <button type="button" onClick={() => props.onOpenChange?.(false)}>
            {props.cancelLabel}
          </button>
          <button type="button" onClick={() => props.onConfirm?.()}>
            {props.confirmLabel}
          </button>
        </div>
      </Show>
    ),
    Dropdown: box,
    Tooltip: box,
    HoverCard: box,
    Badge: (props: { children?: JSX.Element }) => <span>{props.children}</span>,
    CountBadge: (props: { count?: number }) => <span>{props.count}</span>,
    ProgressRing: (props: { fraction?: number }) => (
      <span data-testid="progress-ring">{props.fraction}</span>
    ),
    ProgressPill: (props: { label?: string }) => (
      <span data-testid="progress-pill">{props.label}</span>
    ),
    Spinner: box,
    Skeleton: {},
    EmptyStatePanel: box,
    FileTree: {},
    ColorPicker: {},
    DatePicker: box,
    CommandMenuShell: box,
    ViewShell: box,
    SplitPanel: box,
    DiffView: {},
    QueryChart: (props: { data?: { title?: string } }) => (
      <div data-testid="query-chart">{props.data?.title}</div>
    ),
    Kanban: box,
    Gantt: {},
    CodeMirror: box,
    LexicalMarkdown: box,
    toast: {
      success: vi.fn(),
      failure: vi.fn(),
      alert: vi.fn(),
      loading: vi.fn(),
      promise: (v: unknown) => v,
      embed: vi.fn(),
      custom: vi.fn(),
      dismiss: vi.fn(),
      isNewest: () => false,
    },
  };
}

const SAMPLE_HOSTS: FleetHostSnapshot[] = [
  {
    hostId: 'node-1',
    hostname: 'build-01.internal',
    online: true,
    cpuPercent: 86,
    ramPercent: 60,
    diskPercent: 70,
    updatedAt: '2026-12-21T10:00:00Z',
    ports: [{ port: 8080, protocol: 'tcp', process: 'roxd' }],
    containers: [
      { id: 'c1', name: 'worker', image: 'rox/worker:1', state: 'running' },
      { id: 'c2', name: 'old-job', image: 'rox/job:1', state: 'stopped' },
    ],
  },
  {
    hostId: 'node-2',
    hostname: 'edge-02.internal',
    online: true,
    cpuPercent: 32,
    ramPercent: 45,
    diskPercent: 52,
    updatedAt: '2026-12-21T10:00:00Z',
    ports: [],
    containers: [],
  },
];

const withServerHandlers = {
  ...mod,
  handlers: {
    ...mod.handlers,
    refreshFleet: async () => undefined,
    toolFleetHealth: async () => ({ hosts: SAMPLE_HOSTS }),
    toolRunFix: async () => ({ executed: true }),
  },
};

beforeEach(() => {
  registerExtensionUiKit(makeTestKit());
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

function makeFakeHost(
  granted: Capability[],
  initial: Record<string, unknown> = {}
): Host {
  const store = new Map<string, { value: unknown; revision: number }>();
  for (const [key, value] of Object.entries(initial)) {
    store.set(key, { value, revision: 1 });
  }
  const settings = new Map<string, unknown>();
  const controller = new AbortController();
  return {
    context: {
      packageId: manifest.id,
      version: manifest.version,
      profileId: 'p-test',
      installId: 'i-test',
      locale: 'en',
      signal: controller.signal,
    },
    permissions: {
      has: (cap: Parameters<typeof granted.includes>[0]) =>
        granted.includes(cap),
      onChange: () => () => {},
    },
    settings: {
      get: (key: string) => settings.get(key) as never,
      set: async (key: string, val: unknown) => {
        settings.set(key, val);
      },
      onChange: () => () => {},
    },
    storage: {
      get: async (key: string) => store.get(key) as never,
      set: async (key: string, value: unknown) => {
        const rev = (store.get(key)?.revision ?? 0) + 1;
        store.set(key, { value, revision: rev });
        return { revision: rev };
      },
      delete: async (key: string) => {
        store.delete(key);
      },
      list: async () => [...store.keys()],
    },
    ui: {
      open: vi.fn(async () => {}),
      toast: vi.fn(),
      t: (key: string) => key,
      openBeside: vi.fn(async () => {}),
    },
    log: { info: vi.fn(), warn: vi.fn(), error: vi.fn() },
  } as unknown as Host;
}

describe('rox.machines-glance', () => {
  it('enforces strict allowlisted fix IDs and classifies host health', () => {
    expect(isAllowlistedFixId('prune-stopped-containers')).toBe(true);
    expect(isAllowlistedFixId('rm -rf /')).toBe(false);
    expect(isAllowlistedFixId('clear-build-cache && id')).toBe(false);

    expect(classifyHostHealth(SAMPLE_HOSTS[0], 80, 85)).toBe('warn');
    expect(classifyHostHealth(SAMPLE_HOSTS[1], 80, 85)).toBe('normal');
    expect(summarizeFleet(SAMPLE_HOSTS, 80, 85)).toEqual({
      total: 2,
      online: 2,
      alerts: 1,
      critical: 0,
    });
    expect(
      buildUtilizationChartData(SAMPLE_HOSTS, 'Util')?.points
    ).toHaveLength(6);
  });

  it('renders telemetry rings, pills, chart, status slot, and confirms allowlisted fixes', async () => {
    const testHost = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withServerHandlers,
      granted: ['runtimes.read', 'process.launch'],
    });
    await testHost.activate();
    expect(testHost.registrations().panel).toBe(1);
    expect(testHost.registrations().slot).toBe(1);
    expect(testHost.registrations().backgroundTask).toBe(1);
    expect(testHost.registrations().agentTool).toBe(2);

    const host = makeFakeHost(['runtimes.read', 'process.launch'], {
      [FLEET_SNAPSHOT_KEY]: SAMPLE_HOSTS,
    });
    render(() => (
      <div>
        <FleetPanel host={host} />
        <FleetStatus host={host} />
      </div>
    ));

    await waitFor(() => {
      expect(screen.getByTestId('fleet-host-node-1')).toBeTruthy();
    });
    expect(screen.getByTestId('query-chart')).toBeTruthy();
    expect(screen.getByTestId('machines-glance-status-bar')).toBeTruthy();
    expect(screen.getAllByTestId('progress-ring').length).toBe(6);

    fireEvent.click(
      screen.getByTestId('fleet-fix-node-1-prune-stopped-containers')
    );
    expect(screen.getByRole('dialog')).toBeTruthy();
    fireEvent.click(screen.getByRole('dialog').querySelectorAll('button')[1]);
    await waitFor(() => {
      expect(screen.queryByRole('dialog')).toBeNull();
    });

    await testHost.deactivate();
    expect(testHost.registrations().agentTool).toBe(0);
  });
});
