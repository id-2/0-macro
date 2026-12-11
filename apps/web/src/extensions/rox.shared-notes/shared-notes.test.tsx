import {
  createTestHost,
  type ExtensionManifest,
  type Host,
} from '@macro-inc/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import mod, { activeListenerCount, subscribeNoteRefresh } from './index';
import {
  createProposal,
  deleteAllNotesData,
  listProposals,
  loadNote,
  resolveProposal,
  type SharedNote,
  type SharedNoteError,
  saveNote,
} from './model';
import prevMod from './previous/index';
import prevManifest from './previous/rox-extension.json';
import manifest from './rox-extension.json';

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

function makeHostFromStorage(
  snapshot: Record<string, unknown>,
  maxBytes = 262144
): Host {
  const map = new Map<string, { value: unknown; revision: number }>(
    Object.entries(snapshot).map(([k, v]) => [
      k,
      { value: structuredClone(v), revision: 1 },
    ])
  );
  return {
    context: {
      packageId: 'rox.shared-notes',
      version: '0.1.1',
      profileId: 'p1',
      installId: 'i1',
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
        map.get(k) as { value: T; revision: number } | undefined,
      set: async (k, v) => {
        const rev = (map.get(k)?.revision ?? 0) + 1;
        map.set(k, { value: structuredClone(v), revision: rev });
        return { revision: rev };
      },
      delete: async (k) => {
        map.delete(k);
      },
      list: async (opts) =>
        [...map.keys()].filter((k) => k.startsWith(opts?.prefix ?? '')).sort(),
    },
    permissions: { has: () => true, onChange: () => () => {} },
    settings: {
      get: <T = unknown>(k: string) =>
        (k === 'max-proposal-bytes' ? maxBytes : true) as T,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

const seedNote: SharedNote = {
  documentId: 'note-1',
  title: 'Sprint Plan',
  revision: 1,
  blocks: [
    { id: 'p1', text: 'Intro paragraph', revision: 1 },
    { id: 'p2', text: 'Middle paragraph', revision: 1 },
    { id: 'p3', text: 'Closing paragraph', revision: 1 },
  ],
};

describe('B03 rox.shared-notes', () => {
  it('acceptance §9: two users accept independent edits; undo last reverts p3 without losing U1 edit on p1', async () => {
    const host = makeHostFromStorage({});
    await saveNote(host, seedNote);

    const propA = await createProposal(host, {
      documentId: 'note-1',
      proposalId: 'A',
      blockId: 'p1',
      authorId: 'agent',
      proposedText: 'Intro revised by agent',
      baseRevision: 1,
    });
    const propB = await createProposal(host, {
      documentId: 'note-1',
      proposalId: 'B',
      blockId: 'p3',
      authorId: 'agent',
      proposedText: 'Closing revised by agent',
      baseRevision: 1,
    });

    const resA = await resolveProposal(host, {
      documentId: 'note-1',
      proposalId: propA.id,
      action: 'accept',
      expectedVersion: 1,
      actorId: 'U1',
      role: 'editor',
    });
    expect(resA.proposal.resolvedBy).toBe('U1');
    expect(resA.note.blocks[0]?.text).toBe('Intro revised by agent');

    const resB = await resolveProposal(host, {
      documentId: 'note-1',
      proposalId: propB.id,
      action: 'accept',
      expectedVersion: 1,
      actorId: 'U2',
      role: 'editor',
    });
    expect(resB.proposal.resolvedBy).toBe('U2');
    expect(resB.note.blocks[0]?.text).toBe('Intro revised by agent');
    expect(resB.note.blocks[2]?.text).toBe('Closing revised by agent');

    // U2 undoes B -> p3 reverts, p1 preserves U1's edit
    const undone = await resolveProposal(host, {
      documentId: 'note-1',
      proposalId: propB.id,
      action: 'undo',
      expectedVersion: resB.proposal.version,
      actorId: 'U2',
      role: 'editor',
    });
    expect(undone.proposal.status).toBe('undone');
    expect(undone.note.blocks[2]?.text).toBe('Closing paragraph');
    expect(undone.note.blocks[0]?.text).toBe('Intro revised by agent');

    // B can be redone
    const redone = await resolveProposal(host, {
      documentId: 'note-1',
      proposalId: propB.id,
      action: 'redo',
      expectedVersion: undone.proposal.version,
      actorId: 'U2',
      role: 'editor',
    });
    expect(redone.proposal.status).toBe('accepted');
    expect(redone.note.blocks[2]?.text).toBe('Closing revised by agent');
  });

  it('negative: version_conflict, forbidden viewer, and oversized proposal leave document untouched', async () => {
    const host = makeHostFromStorage({}, 32);
    await saveNote(host, seedNote);
    await createProposal(host, {
      documentId: 'note-1',
      proposalId: 'A',
      blockId: 'p1',
      authorId: 'agent',
      proposedText: 'Short edit',
    });

    await expect(
      resolveProposal(host, {
        documentId: 'note-1',
        proposalId: 'A',
        action: 'accept',
        expectedVersion: 99,
        actorId: 'U1',
        role: 'editor',
      })
    ).rejects.toMatchObject({
      code: 'version_conflict',
    } satisfies Partial<SharedNoteError>);

    await expect(
      resolveProposal(host, {
        documentId: 'note-1',
        proposalId: 'A',
        action: 'accept',
        expectedVersion: 1,
        actorId: 'viewer-1',
        role: 'viewer',
      })
    ).rejects.toMatchObject({ code: 'forbidden' });

    await expect(
      createProposal(host, {
        documentId: 'note-1',
        proposalId: 'big',
        blockId: 'p2',
        authorId: 'agent',
        proposedText: 'x'.repeat(64),
      })
    ).rejects.toMatchObject({ code: 'proposal_too_large' });

    const unchanged = await loadNote(host, 'note-1');
    expect(unchanged?.blocks[0]?.text).toBe('Intro paragraph');
  });

  it('cleanup & diagnose: disable leaves 0 registrations/listeners, data persists, deleteData clears, 0.1.0 rollback works', async () => {
    const th = createTestHost({
      manifest: webOnlyManifest(manifest),
      module: mod,
    });
    await th.activate();
    const unsub = subscribeNoteRefresh(() => {});
    expect(activeListenerCount()).toBeGreaterThan(0);
    expect(th.registrations().panel).toBe(1);

    await th.deactivate();
    unsub();
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);

    // Storage preserved across disable; deleteData clears all keys
    const host = makeHostFromStorage({});
    await saveNote(host, seedNote);
    await createProposal(host, {
      documentId: 'note-1',
      proposalId: 'A',
      blockId: 'p1',
      authorId: 'agent',
      proposedText: 'Pending edit',
    });
    expect((await listProposals(host, 'note-1')).length).toBe(1);
    const removed = await deleteAllNotesData(host);
    expect(removed).toBe(2);
    expect(await loadNote(host, 'note-1')).toBeUndefined();

    // Diagnose reports missing permission
    const diagHost = makeHostFromStorage({});
    const missingPermHost: Host = {
      ...diagHost,
      permissions: { has: () => false, onChange: () => () => {} },
    };
    const diag = await mod.diagnose!(missingPermHost);
    expect(diag).toEqual([
      { code: 'permission_revoked', messageKey: 'diag_missing_sessions_read' },
    ]);

    // Previous version 0.1.0 activates and deactivates cleanly for rollback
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
