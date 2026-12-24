// Web tests for `rox.agent-browser` (B01): acceptance success, negative, cleanup.
import type { ExtensionManifest, Host } from '@rox-one/extension-sdk';
import { createTestHost, fixtureRef } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  getExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { fireEvent, render, waitFor } from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import module, { activeListenerCount } from './index';
import {
  type BrowserSessionRecord,
  deleteBrowserData,
  isAllowedBrowserUrl,
  safePreviewSrc,
} from './model';
import previousModule from './previous/index';
import previousRawManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import {
  BrowserPreviewCard,
  BrowserToolbarAction,
  SettingsPage,
} from './views';

function installTestUiKit(): void {
  const base = getExtensionUiKit();
  const Box = (props: Record<string, unknown>) => (
    <div
      class={props.class as string | undefined}
      data-testid={props['data-testid'] as string | undefined}
      aria-label={props['aria-label'] as string | undefined}
    >
      {props.children as never}
    </div>
  );
  const CardComp = Object.assign(Box, {
    Header: Box,
    Media: Box,
    Body: Box,
    Footer: Box,
    Title: Box,
    Description: Box,
    Metadata: Box,
    Actions: Box,
  });
  const PanelComp = Object.assign(Box, {
    Header: Box,
    Toolbar: Box,
    Body: Box,
    Footer: Box,
  });
  const kit: ExtensionUiKit = {
    ...base,
    Card: CardComp,
    Panel: PanelComp,
    Surface: Box,
    Badge: (props: Record<string, unknown>) => (
      <span
        data-slot="badge"
        data-variant={props.variant as string | undefined}
        data-testid={props['data-testid'] as string | undefined}
        class={props.class as string | undefined}
      >
        {props.children as never}
      </span>
    ),
    Button: (props: Record<string, unknown>) => (
      <button
        type="button"
        disabled={Boolean(props.disabled)}
        aria-pressed={props['aria-pressed'] as boolean | undefined}
        data-testid={props['data-testid'] as string | undefined}
        class={props.class as string | undefined}
        onClick={props.onClick as (() => void) | undefined}
      >
        {props.children as never}
      </button>
    ),
    Input: (props: Record<string, unknown>) => (
      <input
        type="text"
        value={String(props.value ?? '')}
        placeholder={props.placeholder as string | undefined}
        disabled={Boolean(props.disabled)}
        aria-label={props['aria-label'] as string | undefined}
        data-testid={props['data-testid'] as string | undefined}
        onInput={props.onInput as ((e: Event) => void) | undefined}
      />
    ),
    ToggleSwitch: (props: Record<string, unknown>) => (
      <label class={props.class as string | undefined}>
        <input
          type="checkbox"
          role="switch"
          checked={Boolean(props.checked)}
          disabled={Boolean(props.disabled)}
          aria-label={props['aria-label'] as string | undefined}
          data-testid={props['data-testid'] as string | undefined}
          onChange={(e) => {
            const fn = props.onChange as
              | ((checked: boolean) => void)
              | undefined;
            fn?.(e.currentTarget.checked);
          }}
        />
        <span>{props.label as never}</span>
      </label>
    ),
    EmptyStatePanel: (props: Record<string, unknown>) => (
      <div
        role="status"
        data-testid={props['data-testid'] as string | undefined}
      >
        {props.title as string | undefined}
      </div>
    ),
  };
  registerExtensionUiKit(kit);
}

const manifest = rawManifest as unknown as ExtensionManifest;
const webManifest: ExtensionManifest = {
  ...manifest,
  contributions: manifest.contributions.filter(
    (c) =>
      c.kind !== 'agentTool' &&
      c.kind !== 'backgroundTask' &&
      c.kind !== 'executorAdapter' &&
      !(c.kind === 'eventHandler' && c.runsOn === 'server')
  ),
};

function makeFakeHost(
  session: BrowserSessionRecord
): Host & { store: Map<string, BrowserSessionRecord> } {
  const store = new Map<string, BrowserSessionRecord>([
    [`sessions/${session.id}`, session],
  ]);
  return {
    store,
    context: {
      packageId: 'rox.agent-browser',
      version: '0.2.0',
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
        store.has(k)
          ? { value: store.get(k) as unknown as T, revision: 1 }
          : undefined,
      set: async (k, v) => {
        store.set(k, v as BrowserSessionRecord);
        return { revision: 2 };
      },
      delete: async (k) => {
        store.delete(k);
      },
      list: async ({ prefix = '' } = {}) =>
        [...store.keys()].filter((k) => k.startsWith(prefix)),
    },
    permissions: { has: () => true, onChange: () => () => {} },
    settings: {
      get: () => '127.0.0.1, localhost' as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.agent-browser web', () => {
  beforeEach(() => {
    installTestUiKit();
  });

  afterEach(() => {
    resetExtensionUiKit();
  });

  it('success: renders live preview, @e1 refs, takeover toggle, toolbar slot, and revokes control', async () => {
    const rec: BrowserSessionRecord = {
      id: 'bsess-1',
      agentSessionId: 'agent-1',
      runtimeId: 'rt-1',
      state: 'ready',
      control: 'agent',
      currentUrl: 'http://127.0.0.1:8080/form',
      lastFrame: {
        sequence: 2,
        url: 'http://127.0.0.1:8080/form',
        mimeType: 'image/jpeg',
        jpegBase64: '/9j/4AAQSkZJRgABAQ==',
        capturedAtSecs: 100,
        width: 1280,
        height: 720,
      },
      refs: [
        { refId: '@e1', role: 'textbox', name: 'Email', focusable: true },
        { refId: '@e2', role: 'button', name: 'Submit', focusable: true },
      ],
    };
    const host = makeFakeHost(rec);
    const view = render(() =>
      BrowserPreviewCard({
        host,
        callId: 'c1',
        result: {
          browserSessionId: rec.id,
          url: rec.currentUrl,
          state: 'ready',
          control: 'agent',
          frame: rec.lastFrame,
          refs: rec.refs,
        },
      })
    );
    expect(view.getByTestId('browser-state-badge').textContent).toBe(
      'state_live'
    );
    expect(
      view.getByTestId('browser-preview-img').getAttribute('src')
    ).toContain('data:image/jpeg;base64,');

    // Click and fill @e1 accessibility ref
    fireEvent.click(view.getByTestId('btn-ref-click-@e1'));
    expect(await view.findByTestId('browser-status-notice')).toBeTruthy();
    expect(host.store.get('sessions/bsess-1')?.pendingAction?.refId).toBe(
      '@e1'
    );

    // Navigate rejects blocked URL schemes in UI
    const navInput = view.getByTestId(
      'browser-navigate-input'
    ) as HTMLInputElement;
    fireEvent.input(navInput, { target: { value: 'file:///etc/passwd' } });
    fireEvent.click(view.getByTestId('btn-browser-navigate'));
    expect(await view.findByTestId('browser-action-error')).toBeTruthy();

    const fillInput = view.getByTestId(
      'browser-fill-input'
    ) as HTMLInputElement;
    fireEvent.input(fillInput, { target: { value: 'qa@rox.test' } });
    fireEvent.click(view.getByTestId('btn-ref-fill'));
    await waitFor(() => {
      expect(host.store.get('sessions/bsess-1')?.pendingAction?.value).toBe(
        'qa@rox.test'
      );
    });

    // Toggle human takeover on and back off
    const toggle = view.getByTestId('btn-take-over') as HTMLInputElement;
    fireEvent.click(toggle);
    await waitFor(() => {
      expect(view.getByTestId('browser-state-badge').textContent).toBe(
        'state_takeover'
      );
    });
    expect(host.store.get('sessions/bsess-1')?.control).toBe('user');

    fireEvent.click(toggle);
    await waitFor(() => {
      expect(host.store.get('sessions/bsess-1')?.control).toBe('agent');
    });

    // Revoke permanently locks out actions
    fireEvent.click(view.getByTestId('btn-revoke-control'));
    expect(await view.findByTestId('browser-revoked-banner')).toBeTruthy();
    expect(view.getByTestId('browser-state-badge').textContent).toBe(
      'state_revoked'
    );
    expect(host.store.get('sessions/bsess-1')?.control).toBe('revoked');
    expect(
      (view.getByTestId('btn-take-over') as HTMLInputElement).disabled
    ).toBe(true);
    view.unmount();

    // Toolbar slot contribution displays host status and revokes
    const host2 = makeFakeHost({ ...rec, control: 'agent', state: 'ready' });
    const toolbarView = render(() =>
      BrowserToolbarAction({
        host: host2,
        slot: 'browser-toolbar-action',
        props: { targetUrl: 'http://127.0.0.1:8080/page' },
      })
    );
    expect(
      toolbarView.getByTestId('browser-toolbar-url-badge').textContent
    ).toBe('state_live');
    toolbarView.unmount();

    const settingsView = render(() => SettingsPage({ host: host2 }));
    expect(
      settingsView.getByTestId('allowed-hosts-list').textContent
    ).toContain('127.0.0.1');
    settingsView.unmount();
  });

  it('negative: rejects invalid mime, oversized frames, blocked schemes, metadata hosts, and missing permission', async () => {
    expect(
      safePreviewSrc({
        sequence: 1,
        url: 'http://127.0.0.1/x',
        mimeType: 'image/svg+xml',
        jpegBase64: 'PHN2Zz4=',
        capturedAtSecs: 1,
      })
    ).toBeUndefined();

    expect(
      safePreviewSrc({
        sequence: 1,
        url: 'http://127.0.0.1/x',
        mimeType: 'image/png',
        jpegBase64: 'AQID',
        capturedAtSecs: 1,
        width: 2000,
        height: 720,
      })
    ).toBeUndefined();

    for (const badUrl of [
      'file:///etc/passwd',
      'javascript:alert(1)',
      'data:text/html,hi',
      'http://169.254.169.254/latest/meta-data',
      'https://metadata.google.internal/',
      'http://localhost.evil.com/path',
      'http://example.com/non-loopback-http',
    ]) {
      expect(
        isAllowedBrowserUrl(badUrl, [
          '127.0.0.1',
          'localhost',
          '169.254.169.254',
          'example.com',
        ]).ok
      ).toBe(false);
    }

    const host = makeFakeHost({
      id: 'b2',
      agentSessionId: 'a2',
      runtimeId: 'rt',
      state: 'ready',
      control: 'agent',
      currentUrl: 'http://127.0.0.1',
    });
    const noPermHost: Host = {
      ...host,
      permissions: { has: () => false, onChange: () => () => {} },
    };
    const diag = await module.diagnose?.(noPermHost);
    expect(diag?.some((d) => d.code === 'missing_computer_control')).toBe(true);
  });

  it('cleanup: disable leaves 0 registrations and 0 listeners; delete-data purges records; previous rollback loads', async () => {
    expect(manifest.manifestVersion).toBe('0.2');
    expect(manifest.version).toBe('0.2.0');

    const th = createTestHost({
      manifest: webManifest,
      module,
      granted: ['sessions.read', 'computer.control'],
    });
    await th.activate();
    expect(th.registrations().objectAction).toBe(2);
    expect(th.registrations().chatCard).toBe(1);
    expect(th.registrations().slot).toBe(1);
    expect(activeListenerCount()).toBe(1);

    await th.runObjectAction('revoke-control', [fixtureRef('agent-session')]);
    await th.deactivate();
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);

    const fake = makeFakeHost({
      id: 'b3',
      agentSessionId: 'a3',
      runtimeId: 'rt',
      state: 'closed',
      control: 'revoked',
      currentUrl: 'http://127.0.0.1',
    });
    expect(await deleteBrowserData(fake)).toBe(1);
    expect(fake.store.size).toBe(0);

    expect((previousRawManifest as { version: string }).version).toBe('0.1.2');
    expect(previousModule.handlers).toBeDefined();
  });
});
