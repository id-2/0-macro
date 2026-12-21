import type {
  SessionSnapshot,
  SidebarGroupHandler,
} from '@rox-one/extension-sdk';
import {
  createTestHost,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk/testing';
import {
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { render } from 'solid-js/web';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  assignConversationToGroup,
  buildSections,
  type ConversationItem,
  createCustomGroup,
  deleteAllGroupsData,
  deleteCustomGroup,
  executeBulkAction,
  executeBulkReply,
  loadGroupsState,
  pruneDeletedIds,
  renameCustomGroup,
  reorderIds,
  saveGroupsState,
  sortConversations,
} from './groups';
import mod, { activeListenerCount } from './index';
import prevMod from './previous/index';
import prevManifest from './previous/rox-extension.json';
import manifest from './rox-extension.json';
import { GroupsRail } from './views';

function webOnlyManifest(raw: unknown): ExtensionManifest {
  const m = structuredClone(raw) as ExtensionManifest;
  return {
    ...m,
    contributions: m.contributions.filter(
      (c) =>
        c.kind !== 'agentTool' &&
        c.kind !== 'backgroundTask' &&
        !(c.kind === 'eventHandler' && c.runsOn === 'server')
    ),
    migrations: [],
  };
}

function makeHost(
  profileId: string,
  backing: Map<string, { value: unknown; revision: number }>,
  hasWrite = true
): Host {
  return {
    context: {
      packageId: 'rox.conversation-groups',
      version: '0.1.1',
      profileId,
      installId: 'inst-1',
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
      get: async <T = unknown>(k: string) =>
        backing.get(k) as { value: T; revision: number } | undefined,
      set: async (k, v) => {
        const rev = (backing.get(k)?.revision ?? 0) + 1;
        backing.set(k, { value: structuredClone(v), revision: rev });
        return { revision: rev };
      },
      delete: async (k) => {
        backing.delete(k);
      },
      list: async (opts) =>
        [...backing.keys()]
          .filter((k) => k.startsWith(opts?.prefix ?? ''))
          .sort(),
    },
    permissions: {
      has: (cap) => (cap === 'sessions.write' ? hasWrite : true),
      onChange: () => () => {},
    },
    settings: {
      get: <T = unknown>() => 'manual' as T,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

const sampleConversations: ConversationItem[] = [
  {
    id: 'A',
    title: 'Alpha',
    status: 'active',
    kind: 'agent',
    updatedAtMs: 100,
    createdAtMs: 10,
    unread: true,
    editable: true,
  },
  {
    id: 'B',
    title: 'Beta',
    status: 'waiting',
    kind: 'agent',
    updatedAtMs: 200,
    createdAtMs: 20,
    waitingSinceMs: 50,
    unread: false,
    editable: false,
  },
  {
    id: 'C',
    title: 'Gamma',
    status: 'archived',
    kind: 'channel',
    updatedAtMs: 300,
    createdAtMs: 30,
    unread: false,
    editable: true,
  },
];

describe('B08 rox.conversation-groups', () => {
  it('acceptance §9: drags C above A, persists order across restart, isolates per profile, and collapses custom sections', async () => {
    const backing = new Map<string, { value: unknown; revision: number }>();
    const hostP1 = makeHost('profile-1', backing);
    const nextOrder = reorderIds([], ['A', 'B', 'C'], 'C', 'A');
    expect(nextOrder).toEqual(['C', 'A', 'B']);

    await saveGroupsState(hostP1, {
      manualOrder: nextOrder,
      customGroups: [{ id: 'g1', title: 'Focus', memberIds: ['C', 'A'] }],
      collapsedIds: ['custom:g1'],
    });

    // Simulate app restart with new Host instance on same profile storage
    const restartedP1 = makeHost('profile-1', backing);
    const reloaded = await loadGroupsState(restartedP1);
    const sorted = sortConversations(
      sampleConversations,
      'manual',
      reloaded.manualOrder
    );
    expect(sorted.map((c) => c.id)).toEqual(['C', 'A', 'B']);

    const sections = buildSections(
      sampleConversations,
      'manual',
      'custom',
      reloaded
    );
    expect(sections[0]?.id).toBe('custom:g1');
    expect(sections[0]?.collapsed).toBe(true);
    expect(sections[0]?.items.map((c) => c.id)).toEqual(['C', 'A']);

    // Second profile stays isolated
    const hostP2 = makeHost('profile-2', backing);
    const p2State = await loadGroupsState(hostP2);
    expect(p2State.manualOrder).toEqual([]);
  });

  it('negative: heterogeneous bulk archive respects per-item permissions and reports 1 done, 1 refused, 1 unchanged', async () => {
    const backing = new Map<string, { value: unknown; revision: number }>();
    const host = makeHost('profile-1', backing, true);
    const report = await executeBulkAction(
      host,
      sampleConversations,
      'archive'
    );
    expect(report.done).toEqual(['A']);
    expect(report.refused).toEqual([{ id: 'B', reason: 'no_permission' }]);
    expect(report.unchanged).toEqual(['C']);

    // Revoked sessions.write refuses all items without touching any
    const noWriteHost = makeHost('profile-1', backing, false);
    const allRefused = await executeBulkAction(
      noWriteHost,
      sampleConversations,
      'archive'
    );
    expect(allRefused.done).toEqual([]);
    expect(allRefused.refused).toHaveLength(3);
  });

  it('cleanup & diagnose: disable leaves 0 registrations/listeners, pruned deleted id leaves no orphan rows, deleteData clears, 0.1.0 rollback works', async () => {
    const th = createTestHost({
      manifest: webOnlyManifest(manifest),
      module: mod,
    });
    await th.activate();
    expect(th.registrations().panel).toBe(1);
    expect(th.registrations().sidebarGroup).toBe(1);
    expect(activeListenerCount()).toBe(1);

    await th.deactivate();
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);

    // Prune deleted conversation A across disable/re-enable
    const backing = new Map<string, { value: unknown; revision: number }>();
    const host = makeHost('profile-1', backing, false);
    await saveGroupsState(host, {
      manualOrder: ['C', 'A', 'B'],
      customGroups: [{ id: 'g1', title: 'Focus', memberIds: ['A', 'B'] }],
      collapsedIds: [],
    });
    const pruned = pruneDeletedIds(
      await loadGroupsState(host),
      new Set(['B', 'C'])
    );
    expect(pruned.manualOrder).toEqual(['C', 'B']);
    expect(pruned.customGroups[0]?.memberIds).toEqual(['B']);

    // Diagnose detects missing sessions.write
    expect(await mod.diagnose!(host)).toEqual([
      { code: 'permission_revoked', messageKey: 'diag_missing_sessions_write' },
    ]);

    // deleteData clears all profile states
    expect(await deleteAllGroupsData(host)).toBe(1);
    expect((await loadGroupsState(host)).manualOrder).toEqual([]);

    // Previous version 0.1.0 activates and deactivates cleanly
    const thPrev = createTestHost({
      manifest: webOnlyManifest(prevManifest),
      module: prevMod,
    });
    await thPrev.activate();
    expect(thPrev.registrations().panel).toBe(1);
    await thPrev.deactivate();
    expect(Object.values(thPrev.registrations()).every((n) => n === 0)).toBe(
      true
    );
  });

  it('v0.2 sidebarGroup, group CRUD, live sessions.list, and bulk reply fan-out', async () => {
    expect(manifest.manifestVersion).toBe('0.2');
    const sg = manifest.contributions.find((c) => c.kind === 'sidebarGroup');
    expect(sg).toBeDefined();
    expect(sg?.target).toBe('conversations');
    expect(sg?.supportsBulkActions).toBe(true);

    // Group CRUD + drag assignment
    let state = createCustomGroup(
      { manualOrder: [], customGroups: [], collapsedIds: [] },
      'Review',
      'g-review'
    );
    state = renameCustomGroup(state, 'g-review', 'PR Review');
    state = assignConversationToGroup(state, 'g-review', 's1');
    expect(state.customGroups[0]?.title).toBe('PR Review');
    expect(state.customGroups[0]?.memberIds).toEqual(['s1']);
    state = deleteCustomGroup(state, 'g-review');
    expect(state.customGroups).toEqual([]);

    // Bulk reply fan-out with partial results (sent / refused / failed)
    const backing = new Map<string, { value: unknown; revision: number }>();
    const submitted: string[] = [];
    const baseHost = makeHost('profile-1', backing, true);
    const liveHost: Host = {
      ...baseHost,
      data: {
        sessions: {
          list: async (): Promise<SessionSnapshot[]> => [
            {
              ref: { type: 'agent-session', id: 's1', title: 'Alpha' },
              status: 'active',
            },
            {
              ref: { type: 'agent-session', id: 's2', title: 'Beta' },
              status: 'waiting',
            },
            {
              ref: { type: 'agent-session', id: 's3', title: 'Gamma' },
              status: 'active',
            },
          ],
          submit: async (req: {
            sessionId: string;
            value: { text: string };
          }) => {
            if (req.sessionId === 's2') {
              throw Object.assign(new Error('denied'), {
                code: 'permission_denied',
              });
            }
            if (req.sessionId === 's3') {
              throw new Error('network_error');
            }
            submitted.push(`${req.sessionId}:${req.value.text}`);
          },
        },
      } as unknown as Host['data'],
    };

    const report = await executeBulkReply(
      liveHost,
      [
        { sessionId: 's1', title: 'Alpha' },
        { sessionId: 's2', title: 'Beta' },
        { sessionId: 's3', title: 'Gamma' },
      ],
      'Ship it'
    );
    expect(submitted).toEqual(['s1:Ship it']);
    expect(report.sent.map((r) => r.sessionId)).toEqual(['s1']);
    expect(report.refused.map((r) => r.sessionId)).toEqual(['s2']);
    expect(report.failed.map((r) => r.sessionId)).toEqual(['s3']);

    // sidebarGroup projection handler
    const handler = mod.handlers['projectSidebarGroups'] as SidebarGroupHandler;
    const projection = await handler(liveHost, {
      target: 'conversations',
      items: [
        { type: 'agent-session', id: 's1', title: 'Alpha' },
        { type: 'agent-session', id: 's2', title: 'Beta' },
      ],
    });
    expect(projection.groups.length).toBeGreaterThan(0);
    expect(projection.bulkActions?.length).toBeGreaterThan(0);

    // Mount GroupsRail using pure ComponentProps (host only)
    const root = document.createElement('div');
    document.body.appendChild(root);
    const subWrap = () => (p: { children?: unknown }) => p.children;
    registerExtensionUiKit({
      Card: Object.assign(subWrap(), {
        Header: subWrap(),
        Body: subWrap(),
        Footer: subWrap(),
        Title: subWrap(),
        Description: subWrap(),
      }),
      Panel: subWrap(),
      Surface: subWrap(),
      Button: (p: {
        children?: unknown;
        onClick?: () => void;
        disabled?: boolean;
      }) => {
        const el = document.createElement('button');
        el.type = 'button';
        el.disabled = Boolean(p.disabled);
        el.textContent = String(p.children ?? '');
        if (p.onClick) el.addEventListener('click', p.onClick);
        return el;
      },
      ButtonGroup: subWrap(),
      Input: (p: {
        value?: string;
        placeholder?: string;
        onInput?: (e: Event) => void;
      }) => {
        const el = document.createElement('input');
        el.value = p.value ?? '';
        el.placeholder = p.placeholder ?? '';
        if (p.onInput) el.addEventListener('input', p.onInput);
        return el;
      },
      InputGroup: subWrap(),
      TextField: Object.assign(subWrap(), {
        Label: subWrap(),
        TextArea: (p: { placeholder?: string }) => {
          const el = document.createElement('textarea');
          el.placeholder = p.placeholder ?? '';
          return el;
        },
      }),
      Select: Object.assign(subWrap(), {
        Trigger: subWrap(),
        Value: subWrap(),
        Icon: subWrap(),
        Content: subWrap(),
        Listbox: subWrap(),
      }),
      Checkbox: Object.assign(subWrap(), {
        Control: () => null,
        Label: subWrap(),
      }),
      ToggleSwitch: () => null,
      Slider: subWrap(),
      Tabs: () => null,
      TabSelector: subWrap(),
      Dialog: subWrap(),
      ConfirmDialog: () => null,
      Dropdown: subWrap(),
      Tooltip: subWrap(),
      HoverCard: subWrap(),
      Badge: subWrap(),
      CountBadge: () => null,
      ProgressRing: () => null,
      ProgressPill: () => null,
      Spinner: () => null,
      Skeleton: {},
      EmptyStatePanel: (p: { description?: string }) => p.description ?? null,
      FileTree: {},
      ColorPicker: {},
      DatePicker: () => null,
      CommandMenuShell: subWrap(),
      ViewShell: subWrap(),
      SplitPanel: subWrap(),
      DiffView: {},
      QueryChart: () => null,
      Kanban: subWrap(),
      Gantt: {},
      CodeMirror: () => null,
      LexicalMarkdown: subWrap(),
      toast: {
        success: () => {},
        failure: () => {},
        alert: () => {},
        loading: () => {},
        promise: (v: unknown) => v,
        embed: () => {},
        custom: () => {},
        dismiss: () => {},
        isNewest: () => false,
      },
    });
    const dispose = render(() => GroupsRail({ host: liveHost }), root);
    try {
      await vi.waitFor(() => {
        expect(
          root.querySelector('[data-conversation-id="s1"]')
        ).not.toBeNull();
        expect(
          root.querySelector('[data-conversation-id="s2"]')
        ).not.toBeNull();
      });
    } finally {
      dispose();
      root.remove();
      resetExtensionUiKit();
    }
  });
});

afterEach(() => {
  resetExtensionUiKit();
});
