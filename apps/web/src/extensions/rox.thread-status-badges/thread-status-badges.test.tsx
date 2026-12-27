import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import type { JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { normalizeThreadStatus } from './model';
import {
  HeaderStatusBadgeSlot,
  RowStatusBadgeSlot,
  ThreadStatusSettingsPage,
} from './views';

function makeTestKit(): ExtensionUiKit {
  const box = (props: {
    children?: JSX.Element;
    class?: string;
    'data-testid'?: string;
  }) => (
    <div class={props.class} data-testid={props['data-testid']}>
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
    ToggleSwitch: (props: {
      label?: string;
      checked?: boolean;
      onChange?: (checked: boolean) => void;
    }) => (
      <label>
        <input
          type="checkbox"
          checked={props.checked}
          onChange={(event) => props.onChange?.(event.currentTarget.checked)}
        />
        <span>{props.label}</span>
      </label>
    ),
    Slider: box,
    Tabs: box,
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
    EmptyStatePanel: box,
    FileTree: {},
    ColorPicker: {},
    DatePicker: box,
    CommandMenuShell: box,
    ViewShell: box,
    SplitPanel: box,
    DiffView: {},
    QueryChart: box,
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

function makeFakeHost(
  settingsInit: Record<string, boolean> = {},
  sessionStatus = 'waiting'
): Host {
  const settings = new Map<string, boolean>(Object.entries(settingsInit));
  const listeners = new Set<(key: string) => void>();
  const controller = new AbortController();
  return {
    context: {
      packageId: 'rox.thread-status-badges',
      version: '0.1.0',
      profileId: 'p1',
      installId: 'i1',
      locale: 'en',
      signal: controller.signal,
    },
    settings: {
      get: (key: string) => (settings.get(key) ?? true) as never,
      set: async (key: string, val: unknown) => {
        settings.set(key, Boolean(val));
        for (const fn of listeners) fn(key);
      },
      onChange: (fn: (key: string) => void) => {
        listeners.add(fn);
        return () => listeners.delete(fn);
      },
    },
    storage: {
      get: async () => undefined,
      set: async () => ({ revision: 1 }),
      delete: async () => {},
      list: async () => [],
    },
    permissions: {
      has: (cap: string) => cap === 'sessions.read',
      onChange: () => () => {},
    },
    log: { info: vi.fn(), warn: vi.fn(), error: vi.fn() },
    ui: {
      open: vi.fn(async () => {}),
      toast: vi.fn(),
      t: (key: string) => key,
      openBeside: vi.fn(async () => {}),
    },
    data: {
      sessions: {
        get: vi.fn(async (id: string) => ({
          ref: { type: 'agent-session', id, title: 'Session' },
          status: sessionStatus,
        })),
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

describe('rox.thread-status-badges', () => {
  it('normalizes all five status variants', () => {
    expect(normalizeThreadStatus('waiting')).toBe('needs-you');
    expect(normalizeThreadStatus('failed')).toBe('blocked');
    expect(normalizeThreadStatus('queued')).toBe('waiting-dep');
    expect(normalizeThreadStatus('active')).toBe('running');
    expect(normalizeThreadStatus('completed')).toBe('done');
    expect(normalizeThreadStatus('unknown-state')).toBeNull();
  });

  it('renders row and header badges respecting setting toggles', async () => {
    const host = makeFakeHost({ 'show-blocked': false }, 'waiting');
    render(() => (
      <div>
        <RowStatusBadgeSlot
          host={host}
          slot="session-row-status"
          props={{ sessionId: 's1', state: 'running' }}
        />
        <RowStatusBadgeSlot
          host={host}
          slot="session-row-status"
          props={{ sessionId: 's2', state: 'blocked' }}
        />
        <HeaderStatusBadgeSlot
          host={host}
          slot="thread-header-row"
          props={{ conversation: 'agent', conversationId: 's1' }}
        />
        <ThreadStatusSettingsPage host={host} />
      </div>
    ));

    expect(screen.getByTestId('thread-row-status-running')).toBeTruthy();
    expect(screen.queryByTestId('thread-row-status-blocked')).toBeNull();
    await screen.findByTestId('thread-header-status-needs-you');

    fireEvent.click(screen.getByLabelText('setting_show-running_label'));
    expect(screen.queryByTestId('thread-row-status-running')).toBeNull();
  });
});
