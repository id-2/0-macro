import type {
  ExtensionManifest,
  Host,
  ObjectRef,
  SessionSnapshot,
  TaskSnapshot,
} from '@rox-one/extension-sdk';
import { createTestHost, fixtureRef } from '@rox-one/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it, vi } from 'vitest';
import { computeFitTransform, layoutGraph } from './core/layout';
import { type GraphEvent, reduceGraphEvents } from './core/reducer';
import {
  deletePackageData,
  getGraphHub,
  hydrateGraphFromHost,
  listenerCount,
  loadProjectAreas,
  openGraphHub,
  openNodeSource,
  PROJECT_AREAS_KEY,
  saveProjectAreas,
  saveViewPreferences,
  VIEW_PREFS_KEY,
} from './core/store';
import moduleCurrent from './index';
import modulePrevious from './previous/index';
import previousManifestJson from './previous/rox-extension.json';
import manifestJson from './rox-extension.json';
import { AgentGraphPanel } from './views';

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

function baseStream(): GraphEvent[] {
  return [
    {
      eventId: 'e1',
      kind: 'task.created',
      occurredAt: '2026-12-11T00:00:01Z',
      taskId: 'T',
      label: 'Ship Chain 1',
      status: 'running',
    },
    {
      eventId: 'e2',
      kind: 'session.started',
      occurredAt: '2026-12-11T00:00:02Z',
      sessionId: 'S',
      taskId: 'T',
      label: 'Session S',
      status: 'running',
    },
    {
      eventId: 'e3',
      kind: 'tool.started',
      occurredAt: '2026-12-11T00:00:03Z',
      sessionId: 'S',
      callId: 'C1',
      label: 'read_file',
      status: 'running',
    },
    {
      eventId: 'e4',
      kind: 'subagent.started',
      occurredAt: '2026-12-11T00:00:04Z',
      sessionId: 'S',
      runId: 'R1',
      label: 'Subagent R1',
      status: 'running',
    },
    {
      eventId: 'e5',
      kind: 'tool.started',
      occurredAt: '2026-12-11T00:00:05Z',
      sessionId: 'S',
      parentRunId: 'R1',
      callId: 'C2',
      label: 'rg_search',
      status: 'running',
    },
    {
      eventId: 'e6',
      kind: 'subagent.finished',
      occurredAt: '2026-12-11T00:00:10Z',
      sessionId: 'S',
      runId: 'R1',
      label: 'Subagent R1',
      status: 'done',
    },
  ];
}

describe('B09 rox.agent-graph', () => {
  // (a) Acceptance success test (rox-fable-5.2 §9 & B09.json)
  it('builds one node per run with exact edges and navigates from R1 to session S', async () => {
    const stream = baseStream();
    const visibility = { canViewSession: (id: string) => id === 'S' };
    const snap = reduceGraphEvents(stream, visibility);

    expect(snap.nodes.map((n) => n.id).sort()).toEqual([
      'C1',
      'C2',
      'R1',
      'S',
      'T',
    ]);
    expect(snap.nodes).toHaveLength(5);
    expect(snap.edges.map((e) => `${e.from}-${e.to}`).sort()).toEqual([
      'R1-C2',
      'S-C1',
      'S-R1',
      'T-S',
    ]);
    const r1 = snap.nodes.find((n) => n.id === 'R1');
    expect(r1?.status).toBe('done');

    // Layout places all 5 nodes without losing edges.
    const laid = layoutGraph(snap.nodes, new Map([['R1', false]]));
    expect(laid.nodes).toHaveLength(5);
    expect(laid.edges).toHaveLength(4);

    // Jump to source from node R1 opens session S.
    const sessionRef: ObjectRef<'agent-session'> = {
      type: 'agent-session',
      id: 'S',
      title: 'Session S',
    };
    const sessionsGet = vi.fn(
      async (id: string): Promise<SessionSnapshot> => ({
        ref: { ...sessionRef, id },
        status: 'running',
        taskId: 'T',
      })
    );
    const openSpy = vi.fn(async () => {});
    const nav = await openNodeSource(
      {
        data: { sessions: { get: sessionsGet }, tasks: { get: vi.fn() } },
        ui: { open: openSpy },
      } as never,
      r1!
    );
    expect(sessionsGet).toHaveBeenCalledWith('S');
    expect(openSpy).toHaveBeenCalledWith('agent-graph', sessionRef);
    expect(nav.navigatedTo).toEqual(sessionRef);
    expect(nav.anchorNodeId).toBe('R1');
  });

  // (b) Negative test: duplicates, reordered stream, hidden branch H, and revoked permission
  it('ignores duplicates and reordering, never exposes hidden branch H, and respects revoked permissions', async () => {
    const stream = baseStream();
    const hiddenEvents: GraphEvent[] = [
      {
        eventId: 'eh1',
        kind: 'session.delegated',
        occurredAt: '2026-12-11T00:00:06Z',
        sessionId: 'H',
        parentSessionId: 'S',
        label: 'Secret Branch H',
        status: 'running',
      },
      {
        eventId: 'eh2',
        kind: 'tool.started',
        occurredAt: '2026-12-11T00:00:07Z',
        sessionId: 'H',
        callId: 'CH1',
        label: 'secret_tool',
        status: 'running',
      },
    ];
    const visibility = { canViewSession: (id: string) => id === 'S' };

    const forward = reduceGraphEvents(
      [...stream, ...stream, ...hiddenEvents],
      visibility
    );
    const reversed = reduceGraphEvents(
      [...stream, ...hiddenEvents, ...stream].reverse(),
      visibility
    );

    expect(forward.nodes).toHaveLength(5);
    expect(forward).toEqual(reversed);

    const serialized = JSON.stringify(forward);
    expect(serialized).not.toContain('"H"');
    expect(serialized).not.toContain('Secret Branch');
    expect(serialized).not.toContain('CH1');
    expect(forward.edges.some((e) => e.from === 'H' || e.to === 'H')).toBe(
      false
    );

    // Revoked sessions.read blocks handler ingestion and reports diagnose problem.
    const sessionsGet = vi.fn(
      async (id: string): Promise<SessionSnapshot> => ({
        ref: fixtureRef('agent-session', id),
        status: 'running',
      })
    );
    const testHost = createTestHost({
      manifest: webManifest,
      module: moduleCurrent,
      data: { 'sessions.get': sessionsGet as never },
    });
    await testHost.activate();
    await testHost.revoke('sessions.read');
    await testHost.emit({
      name: 'session.updated',
      payload: { sessionId: 'S2', status: 'running' },
    });
    expect(sessionsGet).not.toHaveBeenCalled();
    expect(getGraphHub()?.snapshot().nodes).toHaveLength(0);

    const problems = await moduleCurrent.diagnose?.({
      permissions: { has: () => false, onChange: () => () => {} },
    } as never);
    expect(problems?.map((p) => p.code)).toEqual([
      'permission_revoked',
      'permission_revoked',
    ]);
  });

  // (c) Cleanup test: disable -> 0 registrations & 0 listeners -> user data preserved -> re-enable -> delete-data clears it
  it('cleans up on disable, preserves user prefs across re-enable, clears on delete-data, and supports 0.1.0 rollback', async () => {
    const taskRef = fixtureRef('task', 'T1');
    const testHost = createTestHost({
      manifest: webManifest,
      module: moduleCurrent,
      data: {
        'sessions.get': (async (id: string): Promise<SessionSnapshot> => ({
          ref: { type: 'agent-session', id, title: id },
          status: 'running',
        })) as never,
        'tasks.get': (async (): Promise<TaskSnapshot> => ({
          ref: taskRef as ObjectRef<'task'>,
          status: 'running',
        })) as never,
      },
    });
    await testHost.activate();
    expect(testHost.registrations().panel).toBe(2);
    expect(testHost.registrations().eventHandler).toBe(1);

    const unsubscribe = getGraphHub()!.subscribe(() => {});
    expect(listenerCount()).toBe(1);

    // Persist user view preferences in package storage via direct helper.
    const fakeStorage = new Map<string, unknown>();
    const storageHost = {
      storage: {
        get: async (k: string) =>
          fakeStorage.has(k)
            ? { value: fakeStorage.get(k), revision: 1 }
            : undefined,
        set: async (k: string, v: unknown) => {
          fakeStorage.set(k, v);
          return { revision: 1 };
        },
        delete: async (k: string) => {
          fakeStorage.delete(k);
        },
        list: async ({ prefix = '' } = {}) =>
          [...fakeStorage.keys()].filter((k) => k.startsWith(prefix)),
      },
    } as never;
    await saveViewPreferences(storageHost, {
      colorBy: 'status',
      activeOnly: true,
      collapsedIds: ['T'],
    });
    expect(fakeStorage.has(VIEW_PREFS_KEY)).toBe(true);

    // Disable: 0 registrations, 0 listeners, no event reaches handler, user prefs preserved.
    await testHost.deactivate();
    unsubscribe();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(listenerCount()).toBe(0);
    expect(getGraphHub()).toBeUndefined();
    expect(
      await testHost.emit({
        name: 'session.updated',
        payload: { sessionId: 'S1' },
      })
    ).toBe(0);
    expect(fakeStorage.has(VIEW_PREFS_KEY)).toBe(true);

    // Re-enable works cleanly.
    await testHost.activate();
    expect(testHost.registrations().panel).toBe(2);
    await testHost.deactivate();

    // Explicit delete-data clears saved preferences.
    const removed = await deletePackageData(storageHost);
    expect(removed).toBe(1);
    expect(fakeStorage.size).toBe(0);

    // Previous release (0.1.0) activates and deactivates cleanly for rollback verification.
    const rollbackHost = createTestHost({
      manifest: previousWebManifest,
      module: modulePrevious,
      data: {
        'sessions.get': (async (id: string): Promise<SessionSnapshot> => ({
          ref: { type: 'agent-session', id, title: id },
          status: 'running',
        })) as never,
      },
    });
    await rollbackHost.activate();
    expect(rollbackHost.registrations().panel).toBe(1);
    await rollbackHost.deactivate();
    expect(
      Object.values(rollbackHost.registrations()).every((n) => n === 0)
    ).toBe(true);
  });

  it('renders graph nodes as plain text without HTML injection and shows missing-permission alert', () => {
    const hub = openGraphHub();
    hub.ingest(
      {
        eventId: 'xss-1',
        kind: 'session.started',
        occurredAt: '2026-12-11T00:00:00Z',
        sessionId: 'S1',
        label: '<img src=x onerror=alert(1)>Safe Label',
        status: 'running',
      },
      { canViewSession: () => true }
    );
    const uiHost = {
      context: {
        packageId: 'rox.agent-graph',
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
      permissions: { has: () => true, onChange: () => () => {} },
      settings: {
        get: () => 'type' as never,
        set: async () => {},
        onChange: () => () => {},
      },
      log: { info: () => {}, warn: () => {}, error: () => {} },
    } as Host;

    const view = render(() => AgentGraphPanel({ host: uiHost }));
    expect(view.container.querySelector('img')).toBeNull();
    expect(view.container.textContent).toContain('Safe Label');
    view.unmount();

    const deniedHost: Host = {
      ...uiHost,
      permissions: { has: () => false, onChange: () => () => {} },
    };
    const denied = render(() => AgentGraphPanel({ host: deniedHost }));
    expect(
      denied.getByTestId('agent-graph-no-permission').textContent
    ).toContain('error_no_permission');
    denied.unmount();
  });

  it('hydrates session and tool nodes from host.data.sessions.list, get, and journal', async () => {
    const hub = openGraphHub();
    const host = {
      context: {
        packageId: 'rox.agent-graph',
        version: '0.1.1',
        profileId: 'p',
        installId: 'i',
        locale: 'ru',
        signal: new AbortController().signal,
      },
      ui: {
        open: async () => {},
        openBeside: async () => {},
        toast: () => {},
        t: (k: string) => k,
      },
      data: {
        sessions: {
          list: async () => [
            {
              ref: {
                type: 'agent-session',
                id: 'S-hyd',
                title: 'Agent Session',
              },
              status: 'idle',
            },
          ],
          get: async (id: string) => ({
            ref: { type: 'agent-session', id, title: 'Agent Session' },
            status: 'idle',
          }),
          journal: async () => [
            {
              entryId: 'e-tool-1',
              at: '2026-12-12T10:00:00.000Z',
              turn: 1,
              kind: 'tool_call',
              toolCallId: 'call-hyd-1',
              toolName: 'search_web',
              status: 'done',
            },
          ],
        },
      },
      storage: {
        get: async () => undefined,
        set: async () => ({ revision: 1 }),
        delete: async () => {},
        list: async () => [],
      },
      permissions: { has: () => true, onChange: () => () => {} },
      settings: {
        get: () => 'type' as never,
        set: async () => {},
        onChange: () => () => {},
      },
      log: { info: () => {}, warn: () => {}, error: () => {} },
    } as unknown as Host;

    await hydrateGraphFromHost(host, 'S-hyd');
    const snap = hub.snapshot({ canViewSession: (id) => id === 'S-hyd' });
    expect(snap.nodes.find((n) => n.id === 'S-hyd')?.label).toBe(
      'Сессия агента'
    );
    expect(snap.nodes.find((n) => n.id === 'call-hyd-1')?.label).toBe(
      'search_web'
    );
  });

  it('transitions running session to done on idle session.updated and ignores unknown updated status', async () => {
    const sessionsGet = vi.fn(
      async (id: string): Promise<SessionSnapshot> => ({
        ref: fixtureRef('agent-session', id),
        status: 'running',
      })
    );
    const testHost = createTestHost({
      manifest: webManifest,
      module: moduleCurrent,
      data: { 'sessions.get': sessionsGet as never },
    });
    await testHost.activate();

    await testHost.emit({
      name: 'session.updated',
      payload: {
        sessionId: 'S-run',
        status: 'running',
        label: 'Agent Session',
      },
    });
    expect(
      getGraphHub()
        ?.snapshot()
        .nodes.find((n) => n.id === 'S-run')?.status
    ).toBe('running');

    await testHost.emit({
      name: 'session.updated',
      payload: {
        sessionId: 'S-run',
        status: 'idle',
        label: 'Named Session Title',
      },
    });
    const node = getGraphHub()
      ?.snapshot()
      .nodes.find((n) => n.id === 'S-run');
    expect(node?.status).toBe('done');
    expect(node?.label).toBe('Named Session Title');

    await testHost.emit({
      name: 'session.updated',
      payload: { sessionId: 'S-unk', status: 'updated' },
    });
    expect(
      getGraphHub()
        ?.snapshot()
        .nodes.find((n) => n.id === 'S-unk')?.status
    ).toBe('idle');

    await testHost.deactivate();
  });

  it('hydrates completed lifecycle journal entry as done and preserves real title over placeholder regardless of order', async () => {
    const hub = openGraphHub();
    const host = {
      context: {
        packageId: 'rox.agent-graph',
        version: '0.1.1',
        profileId: 'p',
        installId: 'i',
        locale: 'ru',
        signal: new AbortController().signal,
      },
      ui: {
        open: async () => {},
        openBeside: async () => {},
        toast: () => {},
        t: (k: string) => k,
      },
      data: {
        sessions: {
          list: async () => [
            {
              ref: {
                type: 'agent-session',
                id: 'S-done',
                title: 'Короткое имя',
              },
              status: 'idle',
            },
          ],
          get: async (id: string) => ({
            ref: { type: 'agent-session', id, title: 'Agent Session' },
            status: 'idle',
          }),
          journal: async () => [
            {
              entryId: 'life-1',
              at: '2026-12-12T10:01:00.000Z',
              turn: 1,
              kind: 'lifecycle',
              status: 'completed',
            },
          ],
        },
      },
      storage: {
        get: async () => undefined,
        set: async () => ({ revision: 1 }),
        delete: async () => {},
        list: async () => [],
      },
      permissions: { has: () => true, onChange: () => () => {} },
      settings: {
        get: () => 'type' as never,
        set: async () => {},
        onChange: () => () => {},
      },
      log: { info: () => {}, warn: () => {}, error: () => {} },
    } as unknown as Host;

    await hydrateGraphFromHost(host, 'S-done');
    // Even if a longer Russian placeholder arrives later, real title stays.
    hub.ingest(
      {
        eventId: 'late-placeholder',
        kind: 'session.updated',
        occurredAt: '2026-12-12T10:02:00.000Z',
        sessionId: 'S-done',
        label: 'Сессия агента',
        status: 'idle',
      },
      { canViewSession: (id) => id === 'S-done' }
    );
    const node = hub
      .snapshot({ canViewSession: (id) => id === 'S-done' })
      .nodes.find((n) => n.id === 'S-done');
    expect(node?.status).toBe('done');
    expect(node?.label).toBe('Короткое имя');
  });

  it('replaces an initial raw UUID label when re-hydrated after session rename at unchanged status', async () => {
    const rawId = '01a26af0-8b31-7eeb-942b-fa4eed809e9c';
    const hub = openGraphHub();
    hub.ingest(
      {
        eventId: 'initial-uuid-event',
        kind: 'session.started',
        occurredAt: '2026-12-12T10:00:00.000Z',
        sessionId: rawId,
        status: 'done',
      },
      { canViewSession: (id) => id === rawId }
    );
    expect(
      hub
        .snapshot({ canViewSession: (id) => id === rawId })
        .nodes.find((n) => n.id === rawId)?.label
    ).toBe(rawId);

    let currentTitle = 'Agent Session';
    const host = {
      context: {
        packageId: 'rox.agent-graph',
        version: '0.1.1',
        profileId: 'p',
        installId: 'i',
        locale: 'ru',
        signal: new AbortController().signal,
      },
      ui: {
        open: async () => {},
        openBeside: async () => {},
        toast: () => {},
        t: (k: string) => k,
      },
      data: {
        sessions: {
          list: async () => [
            {
              ref: { type: 'agent-session', id: rawId, title: currentTitle },
              status: 'done',
            },
          ],
          get: async () => ({
            ref: { type: 'agent-session', id: rawId, title: currentTitle },
            status: 'done',
          }),
          journal: async () => [],
        },
      },
      storage: {
        get: async () => undefined,
        set: async () => ({ revision: 1 }),
        delete: async () => {},
        list: async () => [],
      },
      permissions: { has: () => true, onChange: () => () => {} },
      settings: {
        get: () => 'type' as never,
        set: async () => {},
        onChange: () => () => {},
      },
      log: { info: () => {}, warn: () => {}, error: () => {} },
    } as unknown as Host;

    await hydrateGraphFromHost(host, rawId);
    expect(
      hub
        .snapshot({ canViewSession: (id) => id === rawId })
        .nodes.find((n) => n.id === rawId)?.label
    ).toBe('Сессия агента');

    currentTitle = 'Простое сложение';
    await hydrateGraphFromHost(host, rawId);
    expect(
      hub
        .snapshot({ canViewSession: (id) => id === rawId })
        .nodes.find((n) => n.id === rawId)?.label
    ).toBe('Простое сложение');
  });

  it('keeps shorter human title when lifecycle or session.updated events omit label against a 36-char UUID', async () => {
    const uuid = '01a26b53-3e4d-7aab-b374-7d9e5d0ad53f';
    const title = 'Простое сложение чисел';
    const host = {
      context: {
        packageId: 'rox.agent-graph',
        version: '0.1.1',
        profileId: 'p',
        installId: 'i',
        locale: 'ru',
        signal: new AbortController().signal,
      },
      ui: {
        open: async () => {},
        openBeside: async () => {},
        toast: () => {},
        t: (k: string) => k,
      },
      data: {
        sessions: {
          list: async () => [
            {
              ref: { type: 'agent-session', id: uuid, title },
              status: 'idle',
            },
          ],
          get: async () => ({
            ref: { type: 'agent-session', id: uuid, title },
            status: 'done',
          }),
          journal: async () => [
            {
              entryId: 'life-1',
              kind: 'lifecycle',
              at: '2026-12-12T20:35:59Z',
              status: 'completed',
            },
          ],
        },
      },
      storage: {
        get: async () => undefined,
        set: async () => ({ revision: 1 }),
        delete: async () => {},
        list: async () => [],
      },
      permissions: { has: () => true, onChange: () => () => {} },
      settings: {
        get: () => 'type' as never,
        set: async () => {},
        onChange: () => () => {},
      },
      log: { info: () => {}, warn: () => {}, error: () => {} },
    } as unknown as Host;

    const testHost = createTestHost({
      manifest: webManifest,
      module: moduleCurrent,
      data: {
        'sessions.list': host.data.sessions.list as never,
        'sessions.get': host.data.sessions.get as never,
        'sessions.journal': host.data.sessions.journal as never,
      },
    });
    await testHost.activate();
    const hub = getGraphHub()!;
    await hydrateGraphFromHost(host, uuid);

    hub.ingest(
      {
        eventId: 'status-only-update',
        kind: 'session.updated',
        occurredAt: '2026-12-12T20:36:00Z',
        sessionId: uuid,
        status: 'done',
      },
      { canViewSession: (id) => id === uuid }
    );
    hub.ingest(
      {
        eventId: 'explicit-uuid-fallback',
        kind: 'session.updated',
        occurredAt: '2026-12-12T20:36:01Z',
        sessionId: uuid,
        label: uuid,
        status: 'done',
      },
      { canViewSession: (id) => id === uuid }
    );

    expect(
      hub
        .snapshot({ canViewSession: (id) => id === uuid })
        .nodes.find((n) => n.id === uuid)?.label
    ).toBe(title);
  });

  it('hydrates parent/child edges from actingSessionId and persists project areas under prefs/', async () => {
    const hub = openGraphHub();
    const storage = new Map<string, unknown>();
    const host = {
      context: {
        packageId: 'rox.agent-graph',
        version: '0.1.3',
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
      data: {
        sessions: {
          list: async () => [
            {
              ref: {
                type: 'agent-session',
                id: 'child-1',
                title: 'Child Run',
              },
              status: 'running',
              actingSessionId: 'parent-1',
            },
            {
              ref: {
                type: 'agent-session',
                id: 'parent-1',
                title: 'Parent Run',
              },
              status: 'running',
            },
            {
              ref: {
                type: 'agent-session',
                id: 'orphan-visible',
                title: 'Visible Child',
              },
              status: 'running',
              actingSessionId: 'hidden-parent',
            },
          ],
        },
      },
      storage: {
        get: async (k: string) =>
          storage.has(k) ? { value: storage.get(k), revision: 1 } : undefined,
        set: async (k: string, v: unknown) => {
          storage.set(k, v);
          return { revision: 1 };
        },
        delete: async (k: string) => {
          storage.delete(k);
        },
        list: async ({ prefix = '' } = {}) =>
          [...storage.keys()].filter((k) => k.startsWith(prefix)),
      },
      permissions: { has: () => true, onChange: () => () => {} },
      settings: {
        get: () => 'type' as never,
        set: async () => {},
        onChange: () => () => {},
      },
      log: { info: () => {}, warn: () => {}, error: () => {} },
    } as unknown as Host;

    await hydrateGraphFromHost(host);
    const snap = hub.snapshot();
    expect(
      snap.edges.some((e) => e.from === 'parent-1' && e.to === 'child-1')
    ).toBe(true);
    expect(snap.nodes.some((n) => n.id === 'orphan-visible')).toBe(true);
    expect(snap.nodes.some((n) => n.id === 'hidden-parent')).toBe(false);

    const view = render(() => AgentGraphPanel({ host }));
    expect(
      view.container.querySelector('[data-svg-node-id="parent-1"]')
    ).not.toBeNull();
    expect(
      view.container.querySelector('[data-edge-id="parent-1->child-1"]')
    ).not.toBeNull();
    expect(
      view.container.querySelectorAll('button, input, select, textarea').length
    ).toBe(0);
    view.unmount();

    const fit = computeFitTransform({ width: 1200, height: 600 }, 600, 400);
    expect(fit.zoom).toBeGreaterThanOrEqual(0.35);
    expect(fit.zoom).toBeLessThanOrEqual(1.5);

    await saveProjectAreas(host, [
      {
        id: 'area-core',
        name: 'Core Runtime',
        description: 'Main agent loops',
        nodeIds: ['parent-1', 'child-1'],
      },
    ]);
    expect(storage.has(PROJECT_AREAS_KEY)).toBe(true);
    expect((await loadProjectAreas(host))[0]?.name).toBe('Core Runtime');
    expect(await deletePackageData(host)).toBe(1);
    expect(storage.size).toBe(0);
  });
});
