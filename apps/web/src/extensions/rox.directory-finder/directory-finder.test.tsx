import type { ExtensionManifest } from '@rox-one/extension-sdk';
import { createTestHost, fixtureRef } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  getExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import type { JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import extModule from './index';
import {
  normalizeRevealPath,
  resetDirectoryFinderState,
  revealPathSafely,
  setNativeFinderBridgeForTest,
} from './model';
import manifest from './rox-extension.json';
import { DirectoryFinderSettingsPage, FinderPaneActionSlot } from './views';

function installTestUiKit(): void {
  const base = getExtensionUiKit();
  const Box = (props: {
    children?: JSX.Element;
    class?: string;
    role?: string;
    'data-testid'?: string;
    'aria-label'?: string;
  }) => (
    <div
      class={props.class}
      role={props.role as JSX.AriaAttributes['role']}
      data-testid={props['data-testid']}
      aria-label={props['aria-label']}
    >
      {props.children}
    </div>
  );
  const kit: ExtensionUiKit = {
    ...base,
    Card: Object.assign(Box, { Header: Box, Body: Box, Footer: Box }),
    Badge: (props: {
      children?: JSX.Element;
      'data-testid'?: string;
      class?: string;
    }) => (
      <span class={props.class} data-testid={props['data-testid']}>
        {props.children}
      </span>
    ),
    Button: (props: {
      children?: JSX.Element;
      'data-testid'?: string;
      'aria-label'?: string;
      onClick?: () => void;
    }) => (
      <button
        type="button"
        aria-label={props['aria-label']}
        data-testid={props['data-testid']}
        onClick={() => props.onClick?.()}
      >
        {props.children}
      </button>
    ),
    Input: (props: {
      value?: string;
      placeholder?: string;
      'aria-label'?: string;
      'data-testid'?: string;
      onInput?: (
        event: InputEvent & { currentTarget: HTMLInputElement }
      ) => void;
    }) => (
      <input
        value={props.value ?? ''}
        placeholder={props.placeholder}
        aria-label={props['aria-label']}
        data-testid={props['data-testid']}
        onInput={(event) => props.onInput?.(event)}
      />
    ),
    EmptyStatePanel: (props: { title?: string; 'data-testid'?: string }) => (
      <div role="status" data-testid={props['data-testid']}>
        {props.title}
      </div>
    ),
  };
  registerExtensionUiKit(kit);
}

beforeEach(() => {
  resetDirectoryFinderState();
  installTestUiKit();
});

afterEach(() => {
  cleanup();
  resetDirectoryFinderState();
  resetExtensionUiKit();
});

describe('rox.directory-finder', () => {
  it('normalizes safe local paths and rejects traversal, NUL bytes, and non-local schemes', () => {
    expect(normalizeRevealPath('/Users/dev//app/./src/')).toEqual({
      ok: true,
      normalized: '/Users/dev/app/src',
    });
    expect(normalizeRevealPath('../etc/passwd')).toEqual({
      ok: false,
      errorKey: 'error_path_traversal',
    });
    expect(normalizeRevealPath('/Users/dev/%2e%2e/secret')).toEqual({
      ok: false,
      errorKey: 'error_path_traversal',
    });
    expect(normalizeRevealPath('/Users/dev/file\0.txt')).toEqual({
      ok: false,
      errorKey: 'error_control_char',
    });
    expect(normalizeRevealPath('https://example.com/file')).toEqual({
      ok: false,
      errorKey: 'error_non_local_scheme',
    });
    expect(normalizeRevealPath('file:///etc/passwd')).toEqual({
      ok: false,
      errorKey: 'error_non_local_scheme',
    });
  });

  it('registers actions/slot, falls back honestly when bridge absent, and dispatches when present', async () => {
    const testHost = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      webModule: extModule,
      side: 'web',
    });
    await testHost.activate();
    expect(testHost.registrations().objectAction).toBe(1);
    expect(testHost.registrations().slot).toBe(1);
    expect(testHost.registrations().command).toBe(1);
    expect(testHost.registrations().settingsPage).toBe(1);

    const toastSpy = vi.fn();
    const host = {
      context: { signal: new AbortController().signal },
      settings: { get: () => true, onChange: () => () => {} },
      ui: { t: (k: string) => k, toast: toastSpy },
    } as unknown as Parameters<typeof DirectoryFinderSettingsPage>[0]['host'];

    render(() => (
      <div>
        <FinderPaneActionSlot
          host={host}
          slot="pane-header-action"
          props={{ target: fixtureRef('file', 'report.txt') }}
        />
        <DirectoryFinderSettingsPage host={host} />
      </div>
    ));

    expect(screen.getByTestId('finder-unavailable-notice')).toBeTruthy();

    fireEvent.input(screen.getByTestId('finder-path-input'), {
      target: { value: '/tmp/../../etc/shadow' },
    });
    fireEvent.click(screen.getByTestId('finder-check-button'));
    await Promise.resolve();
    expect(screen.getByTestId('finder-error-banner').textContent).toBe(
      'error_path_traversal'
    );

    fireEvent.input(screen.getByTestId('finder-path-input'), {
      target: { value: '/Users/dev/project/' },
    });
    fireEvent.click(screen.getByTestId('finder-check-button'));
    await Promise.resolve();
    expect(
      screen.getByTestId('finder-normalized-output').textContent
    ).toContain('/Users/dev/project');

    const revealSpy = vi.fn(async () => {});
    setNativeFinderBridgeForTest({ reveal: revealSpy });
    const dispatched = await revealPathSafely('/Users/dev/project/file.ts', {
      isFile: true,
      preferParentDir: true,
    });
    expect(dispatched.ok).toBe(true);
    expect(revealSpy).toHaveBeenCalledWith('/Users/dev/project');

    await testHost.deactivate();
  });
});
