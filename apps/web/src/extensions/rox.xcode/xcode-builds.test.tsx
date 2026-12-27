import type { ExtensionManifest } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  getExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import extModule from './index';
import {
  parseXcresultJson,
  resetXcodeState,
  validateDestination,
  validateProjectPath,
  validateScheme,
} from './model';
import manifest from './rox-extension.json';
import { XcodePanel, XcodeStatusSlot } from './views';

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
  const SelectStub = Object.assign(
    (props: {
      options?: Array<{ value: string; label: string }>;
      value?: { value: string; label: string };
      'aria-label'?: string;
      'data-testid'?: string;
      onChange?: (opt: { value: string; label: string } | null) => void;
    }) => (
      <select
        aria-label={props['aria-label']}
        data-testid={props['data-testid']}
        value={props.value?.value ?? ''}
        onChange={(event) => {
          const opt =
            props.options?.find(
              (item) => item.value === event.currentTarget.value
            ) ?? null;
          props.onChange?.(opt);
        }}
      >
        <For each={props.options}>
          {(opt) => <option value={opt.value}>{opt.label}</option>}
        </For>
      </select>
    ),
    {
      Trigger: Box,
      Value: () => null,
      Icon: () => null,
      Content: Box,
      Listbox: () => null,
    }
  );
  const kit: ExtensionUiKit = {
    ...base,
    Card: Object.assign(Box, {
      Header: Box,
      Body: Box,
      Footer: Box,
      Title: Box,
      Description: Box,
    }),
    Panel: Object.assign(Box, {
      Header: Box,
      Toolbar: Box,
      Body: Box,
      Footer: Box,
    }),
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
      disabled?: boolean;
      'data-testid'?: string;
      onClick?: () => void;
    }) => (
      <button
        type="button"
        disabled={props.disabled}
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
    Select: SelectStub,
    ProgressPill: (props: { label?: string }) => (
      <span data-testid="progress-pill">{props.label}</span>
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
  resetXcodeState();
  installTestUiKit();
});

afterEach(() => {
  cleanup();
  resetXcodeState();
  resetExtensionUiKit();
});

describe('rox.xcode', () => {
  it('validates build inputs and parses nested xcresult diagnostics', () => {
    expect(validateScheme('DemoApp').ok).toBe(true);
    expect(validateScheme('-bad').ok).toBe(false);
    expect(validateScheme('App;id').ok).toBe(false);
    expect(validateDestination('platform=iOS Simulator').ok).toBe(true);
    expect(validateDestination('-derivedDataPath').ok).toBe(false);
    expect(validateProjectPath('../secret.xcodeproj').ok).toBe(false);
    expect(validateProjectPath('ios/Demo.xcodeproj').ok).toBe(true);

    const parsed = parseXcresultJson(
      JSON.stringify({
        buildStatus: 'failed',
        actions: [
          {
            buildResult: {
              issues: {
                errorSummaries: {
                  _values: [
                    {
                      message: { _value: 'Missing symbol' },
                      documentLocationInCreatingWorkspace: {
                        _value: 'App.swift',
                      },
                      startingLineNumber: { _value: '17' },
                    },
                  ],
                },
              },
            },
            actionResult: {
              issues: {
                testFailureSummaries: {
                  _values: [
                    {
                      testCaseName: { _value: 'AuthTests.testExpiredToken' },
                      message: { _value: 'Assertion failed' },
                    },
                  ],
                },
              },
            },
          },
        ],
      })
    );
    expect(parsed.ok).toBe(true);
    expect(parsed.value?.errorCount).toBe(1);
    expect(parsed.value?.testFailureCount).toBe(1);
    expect(parseXcresultJson('not-json').ok).toBe(false);
  });

  it('registers web contributions, fails closed without runner, and renders parsed failures', async () => {
    const testHost = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      webModule: extModule,
      side: 'web',
    });
    await testHost.activate();
    expect(testHost.registrations().panel).toBe(1);
    expect(testHost.registrations().slot).toBe(1);

    const host = {
      context: { signal: new AbortController().signal },
      settings: { get: (_k: string) => undefined, onChange: () => () => {} },
      ui: { t: (k: string) => k, toast: () => {} },
      permissions: { has: () => true, onChange: () => () => {} },
    } as unknown as Parameters<typeof XcodePanel>[0]['host'];

    render(() => (
      <div>
        <XcodeStatusSlot host={host} slot="status-bar-item" props={{}} />
        <XcodePanel host={host} />
      </div>
    ));

    expect(screen.getByTestId('xcode-runner-badge').textContent).toBe(
      'ui_runner_unavailable'
    );

    fireEvent.input(screen.getByTestId('xcode-scheme-input'), {
      target: { value: 'DemoApp' },
    });
    fireEvent.click(screen.getByTestId('xcode-queue-button'));
    expect(screen.getByTestId('xcode-error-banner').textContent).toBe(
      'error_executor_unavailable'
    );
    expect(screen.getByTestId('xcode-status-badge').textContent).toBe(
      'ui_status_unavailable'
    );

    fireEvent.input(screen.getByTestId('xcode-xcresult-input'), {
      target: {
        value: JSON.stringify({
          errors: [{ message: 'Compile error', file: 'Main.swift', line: 9 }],
          testFailures: [{ testName: 'SmokeTest', message: 'Boom' }],
        }),
      },
    });
    fireEvent.click(screen.getByTestId('xcode-parse-button'));
    expect(
      screen.getByTestId('xcode-diagnostics-summary').textContent
    ).toContain('Compile error');
    expect(screen.getByTestId('xcode-status-issues').textContent).toBe('2');

    await testHost.deactivate();
  });
});
