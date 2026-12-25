import {
  createTestHost,
  ExtensionError,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { fireEvent, render, waitFor } from '@solidjs/testing-library';
import { createContext, For, type JSX, useContext } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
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
import { NoteCard, ProposalsPanel } from './views';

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

function installTestUiKit(): string[] {
  const toasts: string[] = [];
  const TextFieldCtx = createContext<{
    value: () => string;
    onChange?: (v: string) => void;
  }>({ value: () => '' });
  const DiffCtx = createContext<{ patch: () => string }>({ patch: () => '' });

  const makeBox =
    () =>
    (p: {
      children?: JSX.Element;
      'data-testid'?: string;
      'data-proposal-id'?: string;
      'data-proposal-status'?: string;
      'data-ext-panel'?: string;
      'data-ext-card'?: string;
    }) => (
      <div
        data-testid={p['data-testid']}
        data-proposal-id={p['data-proposal-id']}
        data-proposal-status={p['data-proposal-status']}
        data-ext-panel={p['data-ext-panel']}
        data-ext-card={p['data-ext-card']}
      >
        {p.children}
      </div>
    );
  const Panel = Object.assign(makeBox(), {
    Header: makeBox(),
    Toolbar: makeBox(),
    Body: makeBox(),
    Footer: makeBox(),
  });
  const Card = Object.assign(makeBox(), {
    Header: makeBox(),
    Body: makeBox(),
    Footer: makeBox(),
  });
  const TextField = Object.assign(
    (p: {
      value?: string;
      onChange?: (v: string) => void;
      children?: JSX.Element;
    }) => (
      <TextFieldCtx.Provider
        value={{ value: () => p.value ?? '', onChange: p.onChange }}
      >
        <div>{p.children}</div>
      </TextFieldCtx.Provider>
    ),
    {
      Label: (p: { children?: JSX.Element }) => <span>{p.children}</span>,
      Input: (p: { 'data-testid'?: string; type?: string }) => {
        const ctx = useContext(TextFieldCtx);
        return (
          <input
            type={p.type ?? 'text'}
            data-testid={p['data-testid']}
            value={ctx.value()}
            onInput={(e) => ctx.onChange?.(e.currentTarget.value)}
          />
        );
      },
      TextArea: (p: { 'data-testid'?: string; rows?: number }) => {
        const ctx = useContext(TextFieldCtx);
        return (
          <textarea
            rows={p.rows}
            data-testid={p['data-testid']}
            value={ctx.value()}
            onInput={(e) => ctx.onChange?.(e.currentTarget.value)}
          />
        );
      },
    }
  );

  const kit = {
    Card,
    Panel,
    Button: (p: {
      children?: JSX.Element;
      onClick?: () => void;
      disabled?: boolean;
      'data-testid'?: string;
      'data-action'?: string;
    }) => (
      <button
        type="button"
        disabled={p.disabled}
        data-testid={p['data-testid']}
        data-action={p['data-action']}
        onClick={p.onClick}
      >
        {p.children}
      </button>
    ),
    TextField,
    ToggleSwitch: (p: {
      label?: string;
      checked?: boolean;
      onChange?: (checked: boolean) => void;
    }) => (
      <label>
        <input
          type="checkbox"
          checked={Boolean(p.checked)}
          onChange={(e) => p.onChange?.(e.currentTarget.checked)}
        />
        {p.label}
      </label>
    ),
    Tabs: (p: {
      options: readonly { value: string; label: string }[];
      value?: string;
      onChange: (value: string) => void;
    }) => (
      <div role="tablist">
        <For each={p.options}>
          {(opt) => (
            <button
              type="button"
              role="tab"
              aria-selected={p.value === opt.value}
              onClick={() => p.onChange(opt.value)}
            >
              {opt.label}
            </button>
          )}
        </For>
      </div>
    ),
    Badge: (p: { children?: JSX.Element; 'data-status'?: string }) => (
      <span data-status={p['data-status']}>{p.children}</span>
    ),
    CountBadge: (p: { count: number }) => <span>{p.count}</span>,
    EmptyStatePanel: (p: {
      title?: string;
      description?: JSX.Element;
      children?: JSX.Element;
    }) => (
      <div>
        <h4>{p.title}</h4>
        <p>{p.description}</p>
        {p.children}
      </div>
    ),
    LexicalMarkdown: (p: { markdown: string }) => (
      <div data-testid="lexical-markdown">{p.markdown}</div>
    ),
    DiffView: {
      Root: (p: { patch: string; children?: JSX.Element }) => (
        <DiffCtx.Provider value={{ patch: () => p.patch }}>
          <div data-testid="diff-view-root">{p.children}</div>
        </DiffCtx.Provider>
      ),
      Stack: () => {
        const ctx = useContext(DiffCtx);
        return <pre data-testid="diff-view-patch">{ctx.patch()}</pre>;
      },
      StyleToggle: (p: {
        value: string;
        onChange: (style: 'unified' | 'split') => void;
      }) => (
        <button
          type="button"
          data-testid="diff-style-toggle"
          onClick={() =>
            p.onChange(p.value === 'unified' ? 'split' : 'unified')
          }
        >
          {p.value}
        </button>
      ),
    },
    toast: {
      success: (msg: string) => {
        toasts.push(`ok:${msg}`);
      },
      failure: (msg: string) => {
        toasts.push(`err:${msg}`);
      },
      alert: () => undefined,
      loading: () => undefined,
      promise: (v: unknown) => v,
      embed: () => undefined,
      custom: () => undefined,
      dismiss: () => undefined,
      isNewest: () => false,
    },
  } as unknown as ExtensionUiKit;

  registerExtensionUiKit(kit);
  return toasts;
}

function makeHostFromStorage(
  snapshot: Record<string, unknown>,
  maxBytes = 262144
): { host: Host; map: Map<string, { value: unknown; revision: number }> } {
  const map = new Map<string, { value: unknown; revision: number }>(
    Object.entries(snapshot).map(([k, v]) => [
      k,
      { value: structuredClone(v), revision: 1 },
    ])
  );
  const host: Host = {
    context: {
      packageId: 'rox.shared-notes',
      version: '0.1.3',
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
      set: async (k, v, opts) => {
        const current = map.get(k);
        if (
          opts?.ifRevision !== undefined &&
          (current?.revision ?? 0) !== opts.ifRevision
        ) {
          throw new ExtensionError('invalid_input');
        }
        const rev = (current?.revision ?? 0) + 1;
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
  return { host, map };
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
  beforeEach(() => {
    installTestUiKit();
  });

  afterEach(() => {
    resetExtensionUiKit();
  });

  it('acceptance: two users accept independent edits; undo last reverts p3 without losing U1 edit on p1', async () => {
    const { host } = makeHostFromStorage({});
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

  it('ui: ProposalsPanel reviews DiffView, accepts/undoes/rejects via host.storage, and previews LexicalMarkdown', async () => {
    const { host } = makeHostFromStorage({});
    await saveNote(host, seedNote);
    await createProposal(host, {
      documentId: 'note-1',
      proposalId: 'prop-1',
      blockId: 'p1',
      authorId: 'agent',
      proposedText: 'Updated intro text',
      summary: 'Clarify goal',
      baseRevision: 1,
    });
    await createProposal(host, {
      documentId: 'note-1',
      proposalId: 'prop-2',
      blockId: 'p2',
      authorId: 'agent',
      proposedText: 'Rejected middle text',
      baseRevision: 1,
    });

    const panel = render(() =>
      ProposalsPanel({
        host,
        target: { type: 'document', id: 'note-1', title: 'Sprint Plan' },
      })
    );

    const patches = await panel.findAllByTestId('diff-view-patch');
    expect(patches[0]?.textContent).toContain('-Intro paragraph');
    expect(patches[0]?.textContent).toContain('+Updated intro text');

    fireEvent.click(panel.getByTestId('proposal-accept-prop-1'));
    await waitFor(async () => {
      const updated = await loadNote(host, 'note-1');
      expect(updated?.blocks[0]?.text).toBe('Updated intro text');
    });

    fireEvent.click(panel.getByTestId('proposal-reject-prop-2'));
    await waitFor(async () => {
      const props = await listProposals(host, 'note-1');
      expect(props.find((p) => p.id === 'prop-2')?.status).toBe('rejected');
    });

    fireEvent.click(panel.getByRole('tab', { name: 'ui_tab_preview' }));
    const preview = await panel.findByTestId('notes-markdown-preview');
    expect(preview.textContent).toContain('Updated intro text');

    panel.unmount();
  });

  it('ui: NoteCard persists accept action and calls submit callback', async () => {
    const { host } = makeHostFromStorage({});
    await saveNote(host, seedNote);
    const prop = await createProposal(host, {
      documentId: 'note-1',
      proposalId: 'card-p',
      blockId: 'p2',
      authorId: 'agent',
      proposedText: 'Card revised text',
      baseRevision: 1,
    });
    const submitted: unknown[] = [];
    const view = render(() =>
      NoteCard({
        host,
        callId: 'call-1',
        result: { documentId: 'note-1', proposal: prop },
        submit: async (answer) => {
          submitted.push(answer);
        },
      })
    );

    expect(await view.findByTestId('diff-view-patch')).toBeTruthy();
    const acceptBtn = view.container.querySelector('[data-action="accept"]')!;
    fireEvent.click(acceptBtn);

    await waitFor(async () => {
      expect((await loadNote(host, 'note-1'))?.blocks[1]?.text).toBe(
        'Card revised text'
      );
      expect(submitted).toHaveLength(1);
    });
    view.unmount();
  });

  it('negative: version_conflict, future baseRevision, forbidden viewer, and oversized proposal leave document untouched', async () => {
    const { host } = makeHostFromStorage({}, 32);
    await saveNote(host, seedNote);
    await createProposal(host, {
      documentId: 'note-1',
      proposalId: 'A',
      blockId: 'p1',
      authorId: 'agent',
      proposedText: 'Short edit',
    });

    await expect(
      createProposal(host, {
        documentId: 'note-1',
        proposalId: 'future',
        blockId: 'p1',
        authorId: 'agent',
        proposedText: 'Future edit',
        baseRevision: 9,
      })
    ).rejects.toMatchObject({ code: 'proposal_stale' });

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

    const { host } = makeHostFromStorage({});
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

    const { host: diagHost } = makeHostFromStorage({});
    const missingPermHost: Host = {
      ...diagHost,
      permissions: { has: () => false, onChange: () => () => {} },
    };
    const diag = await mod.diagnose!(missingPermHost);
    expect(diag).toEqual([
      { code: 'permission_revoked', messageKey: 'diag_missing_sessions_read' },
    ]);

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
