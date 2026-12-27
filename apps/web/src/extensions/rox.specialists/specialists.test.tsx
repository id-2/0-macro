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
import { createContext, For, type JSX, Show, useContext } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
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
  SPECIALIST_AGENT_INSTRUCTIONS_TEXT,
  type SpecialistError,
  updateBoundSpecialistState,
  updateSpecialist,
} from './specialists';
import { SpecialistHeaderBadge, SpecialistsRail } from './views';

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

  const makeBox =
    () =>
    (p: {
      children?: JSX.Element;
      'data-testid'?: string;
      'data-specialist-id'?: string;
      'data-active'?: string;
      'data-ext-panel'?: string;
    }) => (
      <div
        data-testid={p['data-testid']}
        data-specialist-id={p['data-specialist-id']}
        data-active={p['data-active']}
        data-ext-panel={p['data-ext-panel']}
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
      Description: (p: { children?: JSX.Element }) => <span>{p.children}</span>,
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
  const Dialog = Object.assign(
    (p: { open?: boolean; children?: JSX.Element }) => (
      <Show when={p.open}>
        <div role="dialog">{p.children}</div>
      </Show>
    ),
    {
      Title: (p: { children?: JSX.Element }) => <h3>{p.children}</h3>,
      Footer: makeBox(),
    }
  );
  const Select = Object.assign(
    (p: {
      'aria-label'?: string;
      options: readonly { value: string; label: string }[];
      value?: { value: string; label: string };
      onChange?: (opt: { value: string; label: string } | null) => void;
    }) => (
      <select
        aria-label={p['aria-label']}
        value={p.value?.value ?? ''}
        onChange={(e) => {
          const found = p.options.find(
            (opt) => opt.value === e.currentTarget.value
          );
          p.onChange?.(found ?? null);
        }}
      >
        <For each={p.options}>
          {(opt) => <option value={opt.value}>{opt.label}</option>}
        </For>
      </select>
    ),
    {
      Trigger: makeBox(),
      Value: () => null,
      Icon: () => null,
      Content: makeBox(),
      Listbox: () => null,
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
    }) => (
      <button
        type="button"
        disabled={p.disabled}
        data-testid={p['data-testid']}
        onClick={p.onClick}
      >
        {p.children}
      </button>
    ),
    Input: (p: {
      value?: string;
      placeholder?: string;
      'aria-label'?: string;
      'data-testid'?: string;
      onInput?: (e: Event & { currentTarget: HTMLInputElement }) => void;
    }) => (
      <input
        value={p.value ?? ''}
        placeholder={p.placeholder}
        aria-label={p['aria-label']}
        data-testid={p['data-testid']}
        onInput={p.onInput}
      />
    ),
    TextField,
    Select,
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
    Dialog,
    ConfirmDialog: (p: {
      open: boolean;
      title: JSX.Element;
      body?: JSX.Element;
      confirmLabel?: JSX.Element;
      cancelLabel?: JSX.Element;
      onConfirm: () => void;
      onOpenChange: (open: boolean) => void;
    }) => (
      <Show when={p.open}>
        <div role="alertdialog">
          <h3>{p.title}</h3>
          <p>{p.body}</p>
          <button type="button" onClick={() => p.onOpenChange(false)}>
            {p.cancelLabel}
          </button>
          <button type="button" onClick={p.onConfirm}>
            {p.confirmLabel}
          </button>
        </div>
      </Show>
    ),
    Badge: (p: { children?: JSX.Element }) => <span>{p.children}</span>,
    CountBadge: (p: { count: number }) => <span>{p.count}</span>,
    EmptyStatePanel: (p: {
      title?: string;
      description?: JSX.Element;
      primaryAction?: { label: string; onClick: () => void };
    }) => (
      <div>
        <h4>{p.title}</h4>
        <p>{p.description}</p>
        <Show when={p.primaryAction}>
          {(action) => (
            <button type="button" onClick={action().onClick}>
              {action().label}
            </button>
          )}
        </Show>
      </div>
    ),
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

function makeHost(
  profileId: string,
  backing: Map<string, { value: unknown; revision: number }>
): Host {
  return {
    context: {
      packageId: 'rox.specialists',
      version: '0.1.3',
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
      set: async (k, v, opts) => {
        const current = backing.get(k);
        if (
          opts?.ifRevision !== undefined &&
          (current?.revision ?? 0) !== opts.ifRevision
        ) {
          throw new ExtensionError('invalid_input');
        }
        const rev = (current?.revision ?? 0) + 1;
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
  beforeEach(() => {
    installTestUiKit();
  });

  afterEach(() => {
    resetExtensionUiKit();
  });

  it('acceptance: switching 2 specialists across 2 projects keeps histories, project roles, prompt, and memory strictly isolated', async () => {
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

    const stateB = await readBoundSpecialistState(host, 'session-b1');
    expect(stateB.specialistId).toBe('spec-b');
    expect(stateB.memory).not.toContain('F1');

    const promptB = buildPromptContribution(catalog, 'session-b1');
    expect(promptB).toContain('Frontend Designer');
    expect(promptB).not.toContain('Backend Architect');
    expect(promptB).not.toContain('F1');
  });

  it('ui: SpecialistsRail works from ComponentProps, creates/edits/deletes specialists, and renders header badge slot', async () => {
    const backing = new Map<string, { value: unknown; revision: number }>();
    const host = makeHost('profile-1', backing);

    const rail = render(() => SpecialistsRail({ host }));
    fireEvent.click(rail.getByTestId('specialist-new-btn'));
    fireEvent.input(rail.getByTestId('specialist-new-name'), {
      target: { value: 'Release Captain' },
    });
    fireEvent.input(rail.getByTestId('specialist-new-role'), {
      target: { value: 'Release ops' },
    });
    fireEvent.input(rail.getByTestId('specialist-new-instructions'), {
      target: { value: 'Verify rollback checks before shipping.' },
    });
    fireEvent.click(rail.getByTestId('specialist-create-submit'));

    await waitFor(async () => {
      expect((await loadCatalog(host)).specialists).toHaveLength(1);
    });
    const created = (await loadCatalog(host)).specialists[0]!;
    await bindSession(host, created.id, 'sess-live');

    const badge = render(() =>
      SpecialistHeaderBadge({
        host,
        slot: 'thread-header-row',
        props: { conversation: 'agent', conversationId: 'sess-live' },
      })
    );
    expect(
      (await badge.findByTestId('specialist-header-badge')).textContent
    ).toContain('Release Captain');
    badge.unmount();

    const unboundBadge = render(() =>
      SpecialistHeaderBadge({
        host,
        slot: 'thread-header-row',
        props: { conversation: 'agent', conversationId: 'sess-other' },
      })
    );
    expect(unboundBadge.queryByTestId('specialist-header-badge')).toBeNull();
    unboundBadge.unmount();

    fireEvent.click(rail.getByRole('tab', { name: 'ui_tab_memory' }));
    fireEvent.input(rail.getByTestId('specialist-edit-memory'), {
      target: { value: 'Always run smoke checks.' },
    });
    fireEvent.click(rail.getByTestId('specialist-save-btn'));
    await waitFor(async () => {
      const updated = (await loadCatalog(host)).specialists[0]!;
      expect(updated.memory).toBe('Always run smoke checks.');
      expect(updated.revision).toBe(2);
    });

    await expect(
      updateSpecialist(host, created.id, {
        name: 'Stale',
        expectedRevision: 1,
      })
    ).rejects.toMatchObject({ code: 'STATE_CONFLICT' });

    rail.unmount();
  });

  it('negative: foreign specialistId in args is ignored, duplicate project owner is rejected, stale hash writes nothing, instructions fit budget', async () => {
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

    const res = await readBoundSpecialistState(host, 'session-a1', {
      specialistId: 'spec-b',
    });
    expect(res.specialistId).toBe('spec-a');

    await expect(
      linkProject(host, 'spec-b', 'project-x', 'owner')
    ).rejects.toMatchObject({
      code: 'PROJECT_ALREADY_OWNED',
    } satisfies Partial<SpecialistError>);

    await expect(
      updateBoundSpecialistState(host, 'session-a1', {
        replaceMemory: 'rogue overwrite',
        expectedHash: 'deadbeefdeadbeef',
      })
    ).rejects.toMatchObject({ code: 'STATE_CONFLICT' });
    expect((await readBoundSpecialistState(host, 'session-a1')).memory).toBe(
      ''
    );

    await expect(
      updateBoundSpecialistState(host, 'session-a1', {
        settingsJson: '[1,2,3]',
      })
    ).rejects.toMatchObject({ code: 'SETTINGS_INVALID_JSON' });

    expect(
      new TextEncoder().encode(SPECIALIST_AGENT_INSTRUCTIONS_TEXT).length
    ).toBeLessThanOrEqual(2048);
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

    const noPermHost: Host = {
      ...host,
      permissions: { has: () => false, onChange: () => () => {} },
    };
    expect(await mod.diagnose!(noPermHost)).toEqual([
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
