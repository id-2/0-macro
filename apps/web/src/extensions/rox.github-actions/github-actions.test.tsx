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
  buildPassRateChartData,
  computePassRatePercent,
  filterWorkflowRuns,
  isSafeGithubHttpsUrl,
  isValidRepoSlug,
  RUNS_STORAGE_KEY,
  type WorkflowRun,
} from './model';
import manifest from './rox-extension.json';
import { ActionsPanel, ActionsThreadRow } from './views';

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
  const Panel = Object.assign(box, {
    Header: box,
    Toolbar: box,
    Body: box,
  });
  const Card = Object.assign(box, { Header: box, Title: box, Body: box });
  return {
    Card,
    Panel,
    Surface: box,
    Button: (props: {
      children?: JSX.Element;
      disabled?: boolean;
      onClick?: () => void;
    }) => (
      <button
        type="button"
        disabled={props.disabled}
        onClick={() => props.onClick?.()}
      >
        {props.children}
      </button>
    ),
    ButtonGroup: box,
    Input: (props: {
      value?: string;
      placeholder?: string;
      'aria-label'?: string;
      onInput?: (
        event: InputEvent & { currentTarget: HTMLInputElement }
      ) => void;
    }) => (
      <input
        value={props.value ?? ''}
        placeholder={props.placeholder}
        aria-label={props['aria-label']}
        onInput={(event) => props.onInput?.(event)}
      />
    ),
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
    ProgressRing: box,
    ProgressPill: box,
    Spinner: box,
    Skeleton: {},
    EmptyStatePanel: (props: { title?: string; description?: string }) => (
      <div>
        <strong>{props.title}</strong>
        <span>{props.description}</span>
      </div>
    ),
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

const SAMPLE_RUNS: WorkflowRun[] = [
  {
    id: 101,
    runNumber: 42,
    repo: 'rox/core',
    workflow: 'CI',
    branch: 'main',
    status: 'in_progress',
    conclusion: null,
    durationSeconds: 95,
    createdAt: '2026-12-21T10:00:00Z',
    htmlUrl: 'https://github.com/rox/core/actions/runs/101',
    jobs: [
      {
        id: 1,
        name: 'test',
        matrixLabel: 'ubuntu-24',
        status: 'in_progress',
        conclusion: null,
      },
    ],
  },
  {
    id: 100,
    runNumber: 41,
    repo: 'rox/core',
    workflow: 'CI',
    branch: 'main',
    status: 'completed',
    conclusion: 'success',
    durationSeconds: 180,
    createdAt: '2026-12-21T09:00:00Z',
    jobs: [
      {
        id: 2,
        name: 'build',
        matrixLabel: 'macos-15',
        status: 'completed',
        conclusion: 'success',
      },
    ],
  },
  {
    id: 99,
    runNumber: 40,
    repo: 'rox/core',
    workflow: 'Release',
    branch: 'feat/x',
    status: 'completed',
    conclusion: 'failure',
    durationSeconds: 120,
    createdAt: '2026-12-21T08:00:00Z',
    jobs: [],
  },
];

const withServerHandlers = {
  ...mod,
  handlers: {
    ...mod.handlers,
    toolListRuns: async () => ({ runs: SAMPLE_RUNS }),
    toolRerun: async () => ({ ok: true }),
    toolCancel: async () => ({ ok: true }),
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

describe('rox.github-actions', () => {
  it('validates repo slugs, HTTPS URLs, filters, and pass-rate trend chart', () => {
    expect(isValidRepoSlug('rox/core')).toBe(true);
    expect(isValidRepoSlug('../evil')).toBe(false);
    expect(isValidRepoSlug('no-slash')).toBe(false);
    expect(
      isSafeGithubHttpsUrl('https://github.com/rox/core/actions/runs/1')
    ).toBe('https://github.com/rox/core/actions/runs/1');
    expect(isSafeGithubHttpsUrl('http://api.github.com/repos/rox/core')).toBe(
      null
    );
    expect(isSafeGithubHttpsUrl('https://evil.example/repos/rox/core')).toBe(
      null
    );

    expect(filterWorkflowRuns(SAMPLE_RUNS, 'completed', '', 10)).toHaveLength(
      2
    );
    expect(filterWorkflowRuns(SAMPLE_RUNS, 'all', 'release', 10)).toHaveLength(
      1
    );
    expect(computePassRatePercent(SAMPLE_RUNS)).toBe(50);

    const chart = buildPassRateChartData(SAMPLE_RUNS, 'Pass rate');
    expect(chart?.mark).toBe('line');
    expect(chart?.categories).toEqual(['#40', '#41']);
    expect(chart?.points.map((p) => p.value)).toEqual([0, 50]);
  });

  it('activates cleanly and renders workflow runs, trend chart, confirm cancel, and thread row', async () => {
    const testHost = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withServerHandlers,
      granted: ['sessions.read', 'network.connect'],
    });
    await testHost.activate();
    expect(testHost.registrations().panel).toBe(1);
    expect(testHost.registrations().slot).toBe(1);
    expect(testHost.registrations().agentTool).toBe(3);

    const host = makeFakeHost(['sessions.read', 'network.connect'], {
      [RUNS_STORAGE_KEY]: SAMPLE_RUNS,
    });
    render(() => (
      <div>
        <ActionsPanel host={host} />
        <ActionsThreadRow host={host} />
      </div>
    ));

    await waitFor(() => {
      expect(screen.getByTestId('github-actions-table')).toBeTruthy();
    });
    expect(screen.getByTestId('query-chart').textContent).toContain(
      'label_chart_pass_rate'
    );
    expect(screen.getByTestId('github-actions-thread-row')).toBeTruthy();

    const row101 = screen.getByTestId('actions-run-101');
    const buttons = row101.querySelectorAll('button');
    fireEvent.click(buttons[1]);
    expect(screen.getByRole('dialog')).toBeTruthy();
    fireEvent.click(screen.getByRole('dialog').querySelectorAll('button')[1]);
    await waitFor(() => {
      expect(screen.queryByRole('dialog')).toBeNull();
    });

    await testHost.deactivate();
    expect(testHost.registrations().agentTool).toBe(0);
  });
});
