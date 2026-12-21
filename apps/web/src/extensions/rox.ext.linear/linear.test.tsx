import type { ExtensionManifest, Host } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  getExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import {
  fireEvent,
  render as renderDom,
  waitFor,
} from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import extensionModule from './index';
import {
  addCachedIssueComment,
  diagnoseLinear,
  extractIssueData,
  filterLinearIssues,
  isValidIssueKey,
  safeHttpsUrl,
  updateCachedIssue,
} from './model';
import rawManifest from './rox-extension.json';
import {
  LinearBrowserPanel,
  LinearIssueCard,
  linearListenerCount,
} from './views';

function webManifest(): ExtensionManifest {
  const m = rawManifest as unknown as ExtensionManifest;
  return {
    ...m,
    contributions: m.contributions.filter(
      (c) =>
        c.kind !== 'agentTool' &&
        !(c.kind === 'eventHandler' && c.runsOn === 'server')
    ),
  };
}

function installTestUiKit(): void {
  const base = getExtensionUiKit();
  const makeBox =
    () => (props: { 'data-testid'?: string; children?: JSX.Element }) => (
      <div data-testid={props['data-testid']}>{props.children}</div>
    );
  const kit: ExtensionUiKit = {
    ...base,
    Card: Object.assign(makeBox(), {
      Header: makeBox(),
      Body: makeBox(),
      Footer: makeBox(),
    }),
    Panel: Object.assign(makeBox(), {
      Header: makeBox(),
      Toolbar: makeBox(),
      Body: makeBox(),
      Footer: makeBox(),
    }),
    SplitPanel: Object.assign(makeBox(), {
      Root: makeBox(),
      Header: makeBox(),
      Toolbar: makeBox(),
      Body: makeBox(),
      Footer: makeBox(),
    }),
    Button: (props: {
      'data-testid'?: string;
      onClick?: () => void;
      children?: JSX.Element;
    }) => (
      <button
        type="button"
        data-testid={props['data-testid']}
        onClick={props.onClick}
      >
        {props.children}
      </button>
    ),
    Input: (props: {
      'data-testid'?: string;
      value?: string;
      onInput?: (e: InputEvent & { currentTarget: HTMLInputElement }) => void;
    }) => (
      <input
        data-testid={props['data-testid']}
        value={props.value}
        onInput={props.onInput}
      />
    ),
    Badge: (props: { 'data-testid'?: string; children?: JSX.Element }) => (
      <span data-testid={props['data-testid']}>{props.children}</span>
    ),
    CountBadge: (props: { count: number }) => <span>{props.count}</span>,
    Tabs: (props: {
      options?: readonly { value: string; label: string }[];
      onChange?: (value: string) => void;
    }) => (
      <div>
        <For each={props.options}>
          {(opt) => (
            <button type="button" onClick={() => props.onChange?.(opt.value)}>
              {opt.label}
            </button>
          )}
        </For>
      </div>
    ),
    Select: Object.assign(makeBox(), {
      Trigger: makeBox(),
      Value: () => <span />,
      Icon: () => null,
      Content: () => null,
      Listbox: () => null,
    }),
    TextField: Object.assign(makeBox(), {
      TextArea: (props: { 'data-testid'?: string }) => (
        <textarea data-testid={props['data-testid']} />
      ),
    }),
    EmptyStatePanel: (props: { title?: string; description?: string }) => (
      <div>
        <span>{props.title}</span>
        <span>{props.description}</span>
      </div>
    ),
  };
  registerExtensionUiKit(kit);
}

describe('rox.ext.linear (D17)', () => {
  beforeEach(() => installTestUiKit());
  afterEach(() => resetExtensionUiKit());
  it('success: validates issue key and renders LinearIssueCard with safe link', () => {
    expect(isValidIssueKey('ENG-1')).toBe(true);
    expect(isValidIssueKey('bad key')).toBe(false);
    expect(safeHttpsUrl('javascript:alert(1)')).toBeUndefined();

    const container = document.createElement('div');
    const fakeHost = {
      ui: { t: (k: string) => k },
    } as unknown as Host;

    const dispose = render(
      () => (
        <LinearIssueCard
          host={fakeHost}
          callId="c1"
          result={{
            data: {
              key: 'ENG-1',
              title: 'Fix login',
              state: 'In Progress',
              assignee: 'Alice',
              url: 'https://linear.app/acme/issue/ENG-1',
            },
          }}
        />
      ),
      container
    );
    expect(container.textContent).toContain('ENG-1');
    expect(container.textContent).toContain('Fix login');
    expect(container.querySelector('a')?.getAttribute('href')).toBe(
      'https://linear.app/acme/issue/ENG-1'
    );
    dispose();
  });

  it('negative: strips unsafe URLs and reports consent revocation immediately', async () => {
    const parsed = extractIssueData({
      data: { key: 'ENG-2', title: 'XSS check', url: 'javascript:alert(1)' },
    });
    expect(parsed?.url).toBeUndefined();

    const revokedHost = {
      permissions: { has: () => false },
    } as unknown as Host;
    const findings = await diagnoseLinear(revokedHost);
    expect(findings[0]?.code).toBe('consent_revoked');
  });

  it('cleanup: disable unregisters all web contributions and stops events', async () => {
    const host = createTestHost({
      manifest: webManifest(),
      module: extensionModule,
    });
    await host.activate();
    expect(host.registrations().panel).toBe(1);
    expect(host.registrations().chatCard).toBe(1);
    expect(host.registrations().command).toBe(1);
    expect(host.registrations().settingsPage).toBe(1);

    await host.deactivate();
    expect(Object.values(host.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(linearListenerCount()).toBe(0);
    expect(
      await host.emit({ name: 'session.updated', payload: { sessionId: 's1' } })
    ).toBe(0);
  });

  it('manifest v0.2 declares all 11 agent tools with at most 2 alwaysListed', () => {
    const m = rawManifest as unknown as ExtensionManifest;
    expect(m.manifestVersion).toBe('0.2');
    expect(m.version).toBe('0.1.3');
    const tools = m.contributions.filter((c) => c.kind === 'agentTool');
    expect(tools).toHaveLength(11);
    expect(
      tools.filter((t) => t.alwaysListed === true).length
    ).toBeLessThanOrEqual(2);
  });

  it('browser model filters issues, updates state/assignee, appends comments, and renders panel', async () => {
    const store = new Map<string, unknown>([
      [
        'browser/issues',
        [
          {
            key: 'ENG-1',
            title: 'Fix login',
            state: 'In Progress',
            assignee: 'Alice',
            cycleId: 'cyc-42',
            url: 'https://linear.app/acme/issue/ENG-1',
          },
          {
            key: 'ENG-2',
            title: 'Add audit log',
            state: 'Todo',
            assignee: 'Bob',
            cycleId: 'cyc-43',
          },
        ],
      ],
      ['browser/cycles', [{ id: 'cyc-42', name: 'Cycle 42' }]],
      [
        'browser/views',
        [{ id: 'v1', name: 'Active Alice', assignee: 'Alice' }],
      ],
      [
        'browser/projects',
        [{ id: 'p1', name: 'Core Parity', state: 'started' }],
      ],
    ]);
    const fakeHost: Host = {
      context: {
        packageId: 'rox.ext.linear',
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
        get: async <T,>(k: string) =>
          store.has(k) ? { value: store.get(k) as T, revision: 1 } : undefined,
        set: async (k, v) => {
          store.set(k, v);
          return { revision: 1 };
        },
        delete: async (k) => {
          store.delete(k);
        },
        list: async () => [...store.keys()],
      },
      permissions: {
        has: (c) => c === 'connections.use' || c === 'sessions.read',
        onChange: () => () => {},
      },
      settings: {
        get: <T,>() => 'state,assignee' as T,
        set: async () => {},
        onChange: () => () => {},
      },
      log: { info: () => {}, warn: () => {}, error: () => {} },
    };

    const issues = store.get('browser/issues') as Array<{
      key: string;
      title: string;
      state?: string;
      assignee?: string;
      cycleId?: string;
    }>;
    expect(
      filterLinearIssues(issues, {
        query: 'login',
        state: 'In Progress',
        assignee: 'Alice',
        cycleId: 'cyc-42',
      })
    ).toHaveLength(1);

    await updateCachedIssue(fakeHost, 'ENG-2', {
      state: 'In Review',
      assignee: 'Alice',
    });
    const afterComment = await addCachedIssueComment(
      fakeHost,
      'ENG-2',
      'Ready for review.'
    );
    expect(afterComment.find((i) => i.key === 'ENG-2')?.state).toBe(
      'In Review'
    );
    expect(
      afterComment.find((i) => i.key === 'ENG-2')?.comments?.[0]?.body
    ).toBe('Ready for review.');

    const ui = renderDom(() => <LinearBrowserPanel host={fakeHost} />);
    await waitFor(() => {
      expect(ui.getByTestId('linear-issues-list')).toBeTruthy();
      expect(ui.container.textContent).toContain('ENG-1');
    });
    const eng2Btn = [...ui.container.querySelectorAll('button')].find((b) =>
      b.textContent?.includes('ENG-2')
    );
    expect(eng2Btn).toBeTruthy();
    if (eng2Btn) fireEvent.click(eng2Btn);
    await waitFor(() => {
      expect(ui.getByTestId('linear-comments-list').textContent).toContain(
        'Ready for review.'
      );
    });
    ui.unmount();
  });
});
