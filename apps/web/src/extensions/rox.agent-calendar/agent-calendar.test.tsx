import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { aggregateTimesheet, buildProjectChartData } from './model';
import { AgentCalendarPanel } from './views';

function makeTestKit(): ExtensionUiKit {
  const box = (props: {
    children?: JSX.Element;
    class?: string;
    role?: string;
    'data-testid'?: string;
  }) => (
    <div
      class={props.class}
      role={props.role as JSX.AriaAttributes['role']}
      data-testid={props['data-testid']}
    >
      {props.children}
    </div>
  );
  const Panel = Object.assign(box, { Header: box, Body: box });
  const Card = Object.assign(box, { Header: box, Title: box, Body: box });
  return {
    Card,
    Panel,
    Surface: box,
    Button: box,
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
      onChange?: (value: string) => void;
    }) => (
      <div role="tablist">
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
    ConfirmDialog: box,
    Dropdown: box,
    Tooltip: box,
    HoverCard: box,
    Badge: (props: { children?: JSX.Element; 'data-testid'?: string }) => (
      <span data-testid={props['data-testid']}>{props.children}</span>
    ),
    CountBadge: box,
    ProgressRing: box,
    ProgressPill: box,
    Spinner: box,
    Skeleton: {},
    EmptyStatePanel: (props: { title?: string; children?: JSX.Element }) => (
      <div>
        <span>{props.title}</span>
        {props.children}
      </div>
    ),
    FileTree: {},
    ColorPicker: {},
    DatePicker: box,
    CommandMenuShell: box,
    ViewShell: box,
    SplitPanel: box,
    DiffView: {},
    QueryChart: (props: { data: { title: string; mark: string } }) => (
      <div data-testid="query-chart">{props.data.title}</div>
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

function makeFakeHost(sessions: unknown[], allowed = true): Host {
  const controller = new AbortController();
  return {
    context: {
      packageId: 'rox.agent-calendar',
      version: '0.1.0',
      profileId: 'p1',
      installId: 'i1',
      locale: 'en',
      signal: controller.signal,
    },
    settings: {
      get: () => undefined as never,
      set: async () => {},
      onChange: () => () => {},
    },
    storage: {
      get: async () => undefined,
      set: async () => ({ revision: 1 }),
      delete: async () => {},
      list: async () => [],
    },
    permissions: {
      has: (cap: string) => cap === 'sessions.read' && allowed,
      onChange: () => () => {},
    },
    log: { info: vi.fn(), warn: vi.fn(), error: vi.fn() },
    ui: {
      open: vi.fn(async () => {}),
      toast: vi.fn(),
      t: (key: string, values?: Record<string, string | number>) =>
        values ? `${key}:${JSON.stringify(values)}` : key,
      openBeside: vi.fn(async () => {}),
    },
    data: {
      sessions: {
        list: vi.fn(async () => sessions),
      },
    },
  } as unknown as Host;
}

beforeEach(() => {
  registerExtensionUiKit(makeTestKit());
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.agent-calendar model and panel', () => {
  it('returns empty-safe aggregates and groups by day and project', () => {
    expect(aggregateTimesheet([])).toEqual({
      totalSessions: 0,
      totalMinutes: 0,
      totalHours: 0,
      byProject: [],
      byDay: [],
    });
    const summary = aggregateTimesheet([
      {
        sessionId: 's1',
        projectId: 'p1',
        projectName: 'Core',
        day: '2026-12-20',
        minutes: 90,
      },
      {
        sessionId: 's2',
        projectId: 'p1',
        projectName: 'Core',
        day: '2026-12-21',
        minutes: 30,
      },
      {
        sessionId: 's3',
        projectId: 'p2',
        projectName: 'Docs',
        day: '2026-12-21',
        minutes: 60,
      },
    ]);
    expect(summary.totalHours).toBe(3);
    expect(summary.totalSessions).toBe(3);
    expect(
      buildProjectChartData(summary, 'Projects', 'Hours').categories
    ).toEqual(['Core', 'Docs']);
  });

  it('switches between day and project charts', async () => {
    const host = makeFakeHost([
      {
        ref: { type: 'agent-session', id: 's1', title: 'Build' },
        status: 'done',
        taskId: 'proj-a',
        modifiedAt: '2026-12-21T10:00:00Z',
        durationMinutes: 120,
      },
    ]);
    render(() => <AgentCalendarPanel host={host} />);
    await screen.findByText('chart_by_day_title');
    fireEvent.click(screen.getByText('tab_by_project'));
    await screen.findByText('chart_by_project_title');
    expect(screen.getByTestId('calendar-total-hours').textContent).toContain(
      '2'
    );
  });

  it('shows empty state when no activity and permission warning when revoked', async () => {
    render(() => <AgentCalendarPanel host={makeFakeHost([], true)} />);
    await screen.findByText('empty_title');
    cleanup();
    render(() => <AgentCalendarPanel host={makeFakeHost([], false)} />);
    expect(
      screen.getAllByText('error_permission_denied').length
    ).toBeGreaterThan(0);
  });
});
