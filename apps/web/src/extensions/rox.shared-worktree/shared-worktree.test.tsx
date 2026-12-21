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
import { type JSX, Show } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import mod from './index';
import {
  createRedactedAudit,
  detectPeerConflicts,
  redactJoinCode,
  SHARED_WORKTREE_KEY,
  type SharedWorktreeState,
} from './model';
import manifest from './rox-extension.json';
import { SharedWorktreePanel } from './views';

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
    Tabs: box,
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

const SAMPLE_STATE: SharedWorktreeState = {
  status: 'active',
  joinFingerprint: redactJoinCode('SUPER-SECRET-TOKEN'),
  changes: [
    {
      path: 'src/app.ts',
      peerId: 'p1',
      peerName: 'Alice',
      startLine: 10,
      endLine: 30,
      updatedAt: '2026-12-21T10:00:00Z',
    },
    {
      path: 'src/app.ts',
      peerId: 'p2',
      peerName: 'Bob',
      startLine: 25,
      endLine: 45,
      updatedAt: '2026-12-21T10:01:00Z',
    },
  ],
  checkpoints: [
    {
      id: 'cp-1',
      label: 'baseline',
      createdAt: '2026-12-21T09:50:00Z',
      fileCount: 2,
    },
  ],
  audit: [],
};

const withServerHandlers = {
  ...mod,
  handlers: {
    ...mod.handlers,
    toolShare: async () => ({ status: 'active' }),
    toolSync: async () => ({ conflicts: [] }),
    toolRewind: async () => ({ rewound: true }),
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

describe('rox.shared-worktree', () => {
  it('redacts raw join tokens from audit entries and detects peer overlaps', () => {
    const raw = 'SECRET-JOIN-9988';
    const audit = createRedactedAudit('enable', `enabled with ${raw}`, raw);
    expect(audit.detail).not.toContain(raw);
    expect(audit.fingerprint).not.toContain(raw);
    expect(audit.fingerprint?.startsWith('code-')).toBe(true);

    const conflicts = detectPeerConflicts(SAMPLE_STATE.changes);
    expect(conflicts).toEqual([
      {
        path: 'src/app.ts',
        peers: ['Alice', 'Bob'],
        startLine: 25,
        endLine: 30,
      },
    ]);
  });

  it('renders conflict banner, peer attribution, and confirms checkpoint rewind', async () => {
    const testHost = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withServerHandlers,
      granted: [
        'sessions.read',
        'projects.read',
        'sessions.share',
        'files.write',
      ],
    });
    await testHost.activate();
    expect(testHost.registrations().panel).toBe(1);
    expect(testHost.registrations().agentTool).toBe(3);

    const host = makeFakeHost(
      ['sessions.read', 'projects.read', 'sessions.share', 'files.write'],
      {
        [SHARED_WORKTREE_KEY]: SAMPLE_STATE,
      }
    );
    render(() => <SharedWorktreePanel host={host} />);

    await waitFor(() => {
      expect(screen.getByTestId('shared-worktree-conflicts')).toBeTruthy();
    });
    expect(
      screen.getByTestId('shared-worktree-access').textContent
    ).not.toContain('SUPER-SECRET-TOKEN');

    fireEvent.click(screen.getByTestId('rewind-cp-1'));
    expect(screen.getByRole('dialog')).toBeTruthy();
    fireEvent.click(screen.getByRole('dialog').querySelectorAll('button')[1]);
    await waitFor(() => {
      expect(screen.queryByRole('dialog')).toBeNull();
    });

    await testHost.deactivate();
    expect(testHost.registrations().agentTool).toBe(0);
  });
});
