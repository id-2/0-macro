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
  filterWorkspaceRepos,
  isSafeWorkspacePath,
  listWorkspaceGroups,
  planSafeSync,
  WORKSPACES_STORAGE_KEY,
  type WorkspaceRepo,
} from './model';
import manifest from './rox-extension.json';
import { WorkspacesPanel } from './views';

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
  const Dialog = Object.assign(
    (props: {
      open?: boolean;
      'aria-label'?: string;
      children?: JSX.Element;
    }) => (
      <Show when={props.open}>
        <div role="dialog" aria-label={props['aria-label']}>
          {props.children}
        </div>
      </Show>
    ),
    { Title: box, Description: box, Footer: box }
  );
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
    Select: (props: {
      options?: Array<{ value: string; label: string }>;
      'aria-label'?: string;
      onChange?: (opt: { value: string; label: string } | null) => void;
    }) => (
      <select
        aria-label={props['aria-label']}
        onChange={(event) => {
          const found =
            props.options?.find((o) => o.value === event.currentTarget.value) ??
            null;
          props.onChange?.(found);
        }}
      >
        <For each={props.options}>
          {(opt) => <option value={opt.value}>{opt.label}</option>}
        </For>
      </select>
    ),
    Checkbox: box,
    ToggleSwitch: box,
    Slider: box,
    Tabs: box,
    TabSelector: box,
    Dialog,
    ConfirmDialog: box,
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

const SAMPLE_REPOS: WorkspaceRepo[] = [
  {
    id: 'r1',
    name: 'core',
    group: 'platform',
    path: '/repos/core',
    branch: 'main',
    dirty: false,
    ahead: 0,
    behind: 3,
  },
  {
    id: 'r2',
    name: 'web',
    group: 'frontend',
    path: '/repos/web',
    branch: 'feat/nav',
    dirty: true,
    ahead: 1,
    behind: 1,
  },
  {
    id: 'r3',
    name: 'infra',
    group: 'platform',
    path: '/repos/infra',
    branch: 'main',
    dirty: false,
    ahead: 2,
    behind: 1,
  },
];

const withServerHandlers = {
  ...mod,
  handlers: {
    ...mod.handlers,
    toolList: async () => ({ repos: SAMPLE_REPOS }),
    toolSync: async () => ({ plan: [] }),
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

describe('rox.workspaces', () => {
  it('filters repos by group/query and plans safe sync without touching dirty/diverged repos', () => {
    expect(isSafeWorkspacePath('/repos/core')).toBe(true);
    expect(isSafeWorkspacePath('../escape')).toBe(false);
    expect(listWorkspaceGroups(SAMPLE_REPOS)).toEqual([
      'all',
      'frontend',
      'platform',
    ]);
    expect(filterWorkspaceRepos(SAMPLE_REPOS, 'platform', 'inf')).toHaveLength(
      1
    );

    const plan = planSafeSync(SAMPLE_REPOS, {
      skipDirty: true,
      canLaunch: true,
    });
    expect(plan.map((r) => r.disposition)).toEqual([
      'fast_forward',
      'skipped_dirty',
      'skipped_diverged',
    ]);
  });

  it('renders repos with badges and opens safe sync preview dialog', async () => {
    const testHost = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withServerHandlers,
      granted: ['projects.read', 'files.read', 'process.launch'],
    });
    await testHost.activate();
    expect(testHost.registrations().panel).toBe(1);
    expect(testHost.registrations().command).toBe(1);
    expect(testHost.registrations().agentTool).toBe(2);

    const host = makeFakeHost(
      ['projects.read', 'files.read', 'process.launch'],
      {
        [WORKSPACES_STORAGE_KEY]: SAMPLE_REPOS,
      }
    );
    render(() => <WorkspacesPanel host={host} />);

    await waitFor(() => {
      expect(screen.getByTestId('workspace-repo-r1')).toBeTruthy();
    });
    fireEvent.click(screen.getByTestId('workspaces-preview-sync'));
    expect(screen.getByRole('dialog')).toBeTruthy();
    expect(screen.getByTestId('sync-preview-r1').textContent).toContain(
      'sync_fast_forward'
    );
    expect(screen.getByTestId('sync-preview-r2').textContent).toContain(
      'sync_skipped_dirty'
    );

    await testHost.deactivate();
    expect(testHost.registrations().agentTool).toBe(0);
  });
});
