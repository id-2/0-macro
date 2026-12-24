// Tests for `rox.side-chat` (D03):
// - Acceptance: /side forks via sessions.fork at m4, loads split transcript via sessions.journal, replies via sessions.submit, returns with main dialog untouched
// - Negative: empty source -> NO_STARTED_TURN, side source -> SIDE_SOURCE, missing permissions -> PERMISSION_DENIED
// - Cleanup: disable leaves 0 registrations, closes active side pane, delete-data wipes storage

import type {
  Capability,
  ExtensionManifest,
  Handler,
  Host,
  ProjectedJournalEntry,
  SessionSnapshot,
} from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { render } from 'solid-js/web';
import { afterEach, describe, expect, it } from 'vitest';
import extensionModule, { deleteExtensionData, diagnose } from './index';
import {
  branchIntoSideChat,
  getChildBacklink,
  increasedForkTitle,
  listSideLinks,
  loadSideTranscript,
  returnToMainDialog,
  sendSideReply,
} from './model';
import {
  activeListenerCount,
  closeRefresh,
  getActiveSidePane,
  openRefresh,
  subscribeRefresh,
} from './refresh';
import manifest from './rox-extension.json';
import { SidePanePanel } from './views';

function installMinimalUiKit(): void {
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
    Input: (p: { value?: string; onInput?: (e: Event) => void }) => {
      const el = document.createElement('input');
      el.type = 'text';
      el.value = p.value ?? '';
      if (p.onInput) el.addEventListener('input', p.onInput);
      return el;
    },
    InputGroup: subWrap(),
    TextField: Object.assign(
      (p: {
        children?: unknown;
        value?: string;
        onChange?: (val: string) => void;
      }) => {
        const container = document.createElement('div');
        container.addEventListener('input', (e) => {
          const target = e.target as HTMLTextAreaElement;
          p.onChange?.(target.value);
        });
        const items = Array.isArray(p.children) ? p.children : [p.children];
        for (const item of items) {
          if (item instanceof Node) container.appendChild(item);
        }
        return container;
      },
      {
        Label: subWrap(),
        TextArea: (p: {
          placeholder?: string;
          'aria-label'?: string;
          disabled?: boolean;
        }) => {
          const el = document.createElement('textarea');
          el.placeholder = p.placeholder ?? '';
          if (p['aria-label']) el.setAttribute('aria-label', p['aria-label']);
          el.disabled = Boolean(p.disabled);
          return el;
        },
      }
    ),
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
    Badge: (p: { children?: unknown; 'data-testid'?: string }) => {
      const el = document.createElement('span');
      if (p['data-testid']) el.setAttribute('data-testid', p['data-testid']);
      el.textContent = String(p.children ?? '');
      return el;
    },
    CountBadge: () => null,
    ProgressRing: () => null,
    ProgressPill: () => null,
    Spinner: () => null,
    Skeleton: {},
    EmptyStatePanel: (p: {
      description?: string;
      primaryAction?: { label: string; onClick: () => void };
    }) => {
      const el = document.createElement('div');
      el.textContent = p.description ?? '';
      if (p.primaryAction) {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.textContent = p.primaryAction.label;
        btn.addEventListener('click', p.primaryAction.onClick);
        el.appendChild(btn);
      }
      return el;
    },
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
}

function makeHostStub(grantedCaps?: readonly Capability[]) {
  const storage = new Map<string, unknown>();
  const mainMessages = [
    { id: 'm1', text: 'first', completed: true, turn: 1 },
    { id: 'm2', text: 'second', completed: true, turn: 2 },
    { id: 'm3', text: 'third', completed: true, turn: 3 },
    { id: 'm4', text: 'fourth', completed: true, turn: 4 },
  ];
  const submitted: { sessionId: string; text: string }[] = [];
  const forkedCalls: {
    sourceSessionId: string;
    teamId: string;
    upToTurn?: number;
    title?: string;
  }[] = [];
  const granted = new Set<Capability>(
    grantedCaps ?? ['sessions.read', 'sessions.start', 'sessions.write']
  );
  let childSeq = 0;

  const host: Host = {
    context: {
      packageId: 'rox.side-chat',
      version: '0.1.3',
      profileId: 'team-p1',
      installId: 'i1',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      openBeside: async () => {},
      toast: () => {},
      t: (k, vals) => (vals ? `${k}:${JSON.stringify(vals)}` : k),
    },
    data: {
      sessions: {
        get: async (id: string): Promise<SessionSnapshot> => ({
          ref: { type: 'agent-session', id, title: 'Main Dialog' },
          status: 'idle',
        }),
        list: async (): Promise<SessionSnapshot[]> => [
          {
            ref: { type: 'agent-session', id: 'C', title: 'Main Dialog' },
            status: 'idle',
          },
        ],
        journal: async (sessionId: string): Promise<ProjectedJournalEntry[]> =>
          mainMessages.map((m) => ({
            entryId: `${sessionId}-${m.id}`,
            at: '2026-12-21T00:00:00Z',
            turn: m.turn,
            kind: 'user_prompt',
            status: 'done',
            text: m.text,
          })),
        fork: async (req: {
          sourceSessionId: string;
          teamId: string;
          upToTurn?: number;
          title?: string;
        }) => {
          forkedCalls.push(req);
          childSeq += 1;
          return {
            sessionId: `K${childSeq}`,
            actingSessionId: req.sourceSessionId,
            copiedTurns: req.upToTurn ?? 0,
          };
        },
        submit: async (req: { sessionId: string; value: { text: string } }) => {
          submitted.push({ sessionId: req.sessionId, text: req.value.text });
        },
      },
    } as unknown as Host['data'],
    storage: {
      get: async <T = unknown>(k: string) =>
        storage.has(k)
          ? { value: storage.get(k) as T, revision: 1 }
          : undefined,
      set: async (k: string, v: unknown) => {
        storage.set(k, v);
        return { revision: 1 };
      },
      delete: async (k: string) => {
        storage.delete(k);
      },
      list: async (opts?: { prefix?: string }) =>
        [...storage.keys()].filter((k) => k.startsWith(opts?.prefix ?? '')),
    },
    permissions: {
      has: (cap) => granted.has(cap),
      onChange: () => () => {},
    },
    settings: {
      get: ((k: string) =>
        k === 'list-visible-rows'
          ? 5
          : k === 'max-links-per-source'
            ? 50
            : true) as Host['settings']['get'],
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
  return { host, storage, mainMessages, submitted, forkedCalls };
}

function makeTestModule() {
  return {
    ...extensionModule,
    handlers: {
      ...extensionModule.handlers,
      toolSideBranch: (async () => ({ childSessionId: 'K1' })) as Handler,
      onSessionClosed: (async () => {}) as Handler,
    },
  };
}

let disposeRender: (() => void) | undefined;
afterEach(() => {
  disposeRender?.();
  disposeRender = undefined;
  closeRefresh();
  document.body.innerHTML = '';
  resetExtensionUiKit();
});

describe('rox.side-chat (D03)', () => {
  it('acceptance: /side forks via sessions.fork at m4, renders split transcript, replies via sessions.submit, returns with main dialog untouched', async () => {
    expect(manifest.manifestVersion).toBe('0.2');
    openRefresh();
    const { host, mainMessages, submitted, forkedCalls } = makeHostStub();
    const mainBefore = structuredClone(mainMessages);

    const outcome = await branchIntoSideChat(host, {
      source: { type: 'agent-session', id: 'C', title: 'Main Dialog' },
      sourceOrigin: 'main',
      messages: mainMessages,
      branchMessageId: 'm4',
      operationId: 'op-1',
    });

    expect(forkedCalls).toEqual([
      {
        sourceSessionId: 'C',
        teamId: 'team-p1',
        upToTurn: 4,
        title: 'Main Dialog (1)',
      },
    ]);
    expect(outcome.link.sourceId).toBe('C');
    expect(outcome.link.childId).toBe('K1');
    expect(outcome.link.actingSessionId).toBe('C');
    expect(outcome.link.copiedTurns).toBe(4);
    expect(outcome.link.branchMessageId).toBe('m4');
    expect(outcome.link.title).toBe('Main Dialog (1)');
    expect(outcome.copiedMessageIds).toEqual(['m1', 'm2', 'm3', 'm4']);
    expect(getActiveSidePane()?.childId).toBe('K1');

    // Render SidePanePanel using pure ComponentProps (no test-only props).
    installMinimalUiKit();
    const root = document.createElement('div');
    document.body.appendChild(root);
    disposeRender = render(() => SidePanePanel({ host }), root);
    await new Promise((r) => setTimeout(r, 0));

    expect(
      root.querySelector('[data-testid="side-chat-backlink"]')?.textContent
    ).toContain('m4');
    expect(root.querySelector('[data-entry-id="C-m1"]')).not.toBeNull();
    expect(root.querySelector('[data-entry-id="K1-m1"]')).not.toBeNull();

    // Verify submit works and return clears active side pane.
    await sendSideReply(host, 'K1', 'x', 1);
    expect(submitted).toEqual([{ sessionId: 'K1', text: 'x' }]);

    const buttons = [...root.querySelectorAll('button')];
    buttons.find((b) => b.textContent === 'ui_return_main')?.click();
    expect(getActiveSidePane()).toBeUndefined();

    // Main dialog untouched & backlink persisted.
    expect(mainMessages).toEqual(mainBefore);
    const links = await listSideLinks(host, 'C');
    expect(links).toHaveLength(1);
    expect(links[0]?.childId).toBe('K1');
    expect((await getChildBacklink(host, 'K1'))?.branchMessageId).toBe('m4');
  });

  it('negative: refuses empty source, nested side source, missing permissions, and handles title collisions', async () => {
    openRefresh();
    const { host, mainMessages } = makeHostStub();

    await expect(
      branchIntoSideChat(host, {
        source: { type: 'agent-session', id: 'E', title: 'Empty' },
        sourceOrigin: 'main',
        messages: [],
        operationId: 'op-empty',
      })
    ).rejects.toThrow('NO_STARTED_TURN');

    await expect(
      branchIntoSideChat(host, {
        source: { type: 'agent-session', id: 'K1', title: 'Main Dialog (1)' },
        sourceOrigin: 'side',
        messages: mainMessages,
        operationId: 'op-nested',
      })
    ).rejects.toThrow('SIDE_SOURCE');

    expect(increasedForkTitle('Main', new Set(['Main (1)', 'Main (2)']))).toBe(
      'Main (3)'
    );
    await expect(sendSideReply(host, 'NOT-A-SIDE', 'hello')).rejects.toThrow(
      'NOT_A_SIDE_BRANCH'
    );

    const readOnly = makeHostStub(['sessions.read']);
    await expect(
      branchIntoSideChat(readOnly.host, {
        source: { type: 'agent-session', id: 'C', title: 'Main Dialog' },
        sourceOrigin: 'main',
        messages: mainMessages,
        operationId: 'op-no-start',
      })
    ).rejects.toThrow('PERMISSION_DENIED');
    await expect(sendSideReply(readOnly.host, 'K1', 'blocked')).rejects.toThrow(
      'PERMISSION_DENIED'
    );

    const noRead = makeHostStub(['sessions.start']);
    await expect(loadSideTranscript(noRead.host, 'C')).rejects.toThrow(
      'PERMISSION_DENIED'
    );
  });

  it('cleanup: disable leaves 0 registrations, closes side pane, and delete-data wipes links', async () => {
    const testHost = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: makeTestModule(),
    });
    await testHost.activate();
    subscribeRefresh(() => {});
    expect(activeListenerCount()).toBe(1);
    expect(testHost.registrations().command).toBe(1);
    expect(testHost.registrations().panel).toBe(2);

    const { host, storage, mainMessages } = makeHostStub();
    expect(await diagnose(host)).toEqual([]);
    await branchIntoSideChat(host, {
      source: { type: 'agent-session', id: 'C', title: 'Main Dialog' },
      sourceOrigin: 'main',
      messages: mainMessages,
      operationId: 'op-clean',
    });
    expect(storage.size).toBe(2);
    returnToMainDialog();
    const removed = await deleteExtensionData(host);
    expect(removed).toBe(2);
    expect(storage.size).toBe(0);

    await testHost.deactivate();
    expect(activeListenerCount()).toBe(0);
    expect(getActiveSidePane()).toBeUndefined();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
  });
});
