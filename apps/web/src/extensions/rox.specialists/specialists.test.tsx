import {
  createTestHost,
  type ExtensionManifest,
  type Host,
} from '@macro-inc/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import mod, { activeListenerCount } from './index';
import prevMod from './previous/index';
import prevManifest from './previous/rox-extension.json';
import manifest from './rox-extension.json';
import {
  bindSession,
  buildPromptContribution,
  createSpecialist,
  deleteAllSpecialistsData,
  linkProject,
  listSpecialistProjects,
  listSpecialistSessions,
  loadCatalog,
  readBoundSpecialistState,
  type SpecialistError,
  updateBoundSpecialistState,
} from './specialists';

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
  backing: Map<string, { value: unknown; revision: number }>
): Host {
  return {
    context: {
      packageId: 'rox.specialists',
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
    permissions: { has: () => true, onChange: () => () => {} },
    settings: {
      get: <T = unknown>() => 3 as T,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('B16 rox.specialists (clean-room)', () => {
  it('acceptance §9: switching 2 specialists across 2 projects keeps histories, project roles, prompt, and memory strictly isolated', async () => {
    const backing = new Map<string, { value: unknown; revision: number }>();
    const host = makeHost('profile-1', backing);

    await createSpecialist(host, {
      id: 'spec-a',
      name: 'Backend Architect',
      role: 'Rust services',
      instructions: 'Review backend contracts and migrations.',
    });
    await createSpecialist(host, {
      id: 'spec-b',
      name: 'Frontend Designer',
      role: 'Design tokens',
      instructions: 'Review SolidJS accessibility and styling.',
    });

    await linkProject(host, 'spec-a', 'project-x', 'owner');
    await linkProject(host, 'spec-b', 'project-y', 'owner');
    await bindSession(host, 'spec-a', 'session-a1', 'project-x');
    await bindSession(host, 'spec-b', 'session-b1', 'project-y');

    // Append fact F1 to A's personal memory
    await updateBoundSpecialistState(host, 'session-a1', {
      appendMemory: 'F1: Use read replicas for analytics.',
    });

    const catalog = await loadCatalog(host);
    expect(
      listSpecialistSessions(catalog, 'spec-a').map((s) => s.sessionId)
    ).toEqual(['session-a1']);
    expect(
      listSpecialistSessions(catalog, 'spec-b').map((s) => s.sessionId)
    ).toEqual(['session-b1']);
    expect(
      listSpecialistProjects(catalog, 'spec-a').map((p) => p.projectId)
    ).toEqual(['project-x']);
    expect(
      listSpecialistProjects(catalog, 'spec-b').map((p) => p.projectId)
    ).toEqual(['project-y']);

    // Read state for B sees NO fact F1
    const stateB = await readBoundSpecialistState(host, 'session-b1');
    expect(stateB.specialistId).toBe('spec-b');
    expect(stateB.memory).not.toContain('F1');

    // Prompt contribution for B contains ONLY B's identity and never leaks A's memory
    const promptB = buildPromptContribution(catalog, 'session-b1');
    expect(promptB).toContain('Frontend Designer');
    expect(promptB).not.toContain('Backend Architect');
    expect(promptB).not.toContain('F1');
  });

  it('negative: foreign specialistId in args is ignored, duplicate project owner is rejected, stale hash writes nothing', async () => {
    const backing = new Map<string, { value: unknown; revision: number }>();
    const host = makeHost('profile-1', backing);

    await createSpecialist(host, {
      id: 'spec-a',
      name: 'A',
      role: 'R1',
      instructions: 'I1',
    });
    await createSpecialist(host, {
      id: 'spec-b',
      name: 'B',
      role: 'R2',
      instructions: 'I2',
    });
    await linkProject(host, 'spec-a', 'project-x', 'owner');
    await bindSession(host, 'spec-a', 'session-a1', 'project-x');

    // Foreign specialistId passed in arguments is ignored; host resolves spec-a from session-a1
    const res = await readBoundSpecialistState(host, 'session-a1', {
      specialistId: 'spec-b',
    });
    expect(res.specialistId).toBe('spec-a');

    // Second owner on project-x rejected
    await expect(
      linkProject(host, 'spec-b', 'project-x', 'owner')
    ).rejects.toMatchObject({
      code: 'PROJECT_ALREADY_OWNED',
    } satisfies Partial<SpecialistError>);

    // Stale hash returns STATE_CONFLICT and writes nothing
    await expect(
      updateBoundSpecialistState(host, 'session-a1', {
        replaceMemory: 'rogue overwrite',
        expectedHash: 'deadbeefdeadbeef',
      })
    ).rejects.toMatchObject({ code: 'STATE_CONFLICT' });
    expect((await readBoundSpecialistState(host, 'session-a1')).memory).toBe(
      ''
    );

    // Invalid JSON settings rejected
    await expect(
      updateBoundSpecialistState(host, 'session-a1', {
        settingsJson: '[1,2,3]',
      })
    ).rejects.toMatchObject({ code: 'SETTINGS_INVALID_JSON' });
  });

  it('cleanup & diagnose: disabling restores standard nav (0 registrations/listeners), data preserved, deleteData clears, 0.1.0 rollback works', async () => {
    const th = createTestHost({
      manifest: webOnlyManifest(manifest),
      module: mod,
    });
    await th.activate();
    expect(th.registrations().panel).toBe(1);
    expect(activeListenerCount()).toBe(1);

    await th.deactivate();
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);

    // Data persists across disable; deleteData clears all records
    const backing = new Map<string, { value: unknown; revision: number }>();
    const host = makeHost('profile-1', backing);
    await createSpecialist(host, {
      id: 'spec-a',
      name: 'A',
      role: 'R1',
      instructions: 'I1',
    });
    expect((await loadCatalog(host)).specialists).toHaveLength(1);
    expect(await deleteAllSpecialistsData(host)).toBe(1);
    expect((await loadCatalog(host)).specialists).toHaveLength(0);

    // Diagnose detects revoked sessions.read
    const noPermHost: Host = {
      ...host,
      permissions: { has: () => false, onChange: () => () => {} },
    };
    expect(await mod.diagnose!(noPermHost)).toEqual([
      { code: 'permission_revoked', messageKey: 'diag_missing_sessions_read' },
    ]);

    // Rollback to 0.1.0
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
});
