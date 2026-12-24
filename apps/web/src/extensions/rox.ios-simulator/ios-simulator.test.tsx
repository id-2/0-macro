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
  dispatchSimulatorActionFailClosed,
  getIosSimState,
  resetIosSimState,
  setHumanTakeover,
  validateSimulatorUdid,
} from './model';
import manifest from './rox-extension.json';
import { IosSimPanel } from './views';

const VALID_UDID = '12345678-1234-4abc-8def-1234567890ab';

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
    Card: Object.assign(Box, { Header: Box, Body: Box, Footer: Box }),
    Panel: Object.assign(Box, { Header: Box, Body: Box, Footer: Box }),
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
      onClick?: () => void;
    }) => (
      <button
        type="button"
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
    ToggleSwitch: (props: {
      label?: string;
      checked?: boolean;
      'data-testid'?: string;
      onChange?: (checked: boolean) => void;
    }) => (
      <label>
        <input
          type="checkbox"
          checked={props.checked}
          data-testid={props['data-testid']}
          onChange={(event) => props.onChange?.(event.currentTarget.checked)}
        />
        <span>{props.label}</span>
      </label>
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
  resetIosSimState();
  installTestUiKit();
});

afterEach(() => {
  cleanup();
  resetIosSimState();
  resetExtensionUiKit();
});

describe('rox.ios-simulator', () => {
  it('validates canonical UUID UDIDs and enforces human takeover lock', () => {
    expect(validateSimulatorUdid(VALID_UDID).ok).toBe(true);
    expect(validateSimulatorUdid('emulator-5554').ok).toBe(false);
    expect(validateSimulatorUdid('../bad').ok).toBe(false);

    setHumanTakeover(true);
    const blocked = dispatchSimulatorActionFailClosed(
      VALID_UDID,
      'agent',
      'tap'
    );
    expect(blocked.ok).toBe(false);
    expect(blocked.errorKey).toBe('error_human_takeover_active');
    expect(getIosSimState().auditLog[0]?.outcome).toBe('refused');
  });

  it('registers split panel, validates UDID in UI, and fails closed without runner', async () => {
    const testHost = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      webModule: extModule,
      side: 'web',
    });
    await testHost.activate();
    expect(testHost.registrations().panel).toBe(1);

    const host = {
      context: { signal: new AbortController().signal },
      settings: { get: () => undefined, onChange: () => () => {} },
      ui: { t: (k: string) => k, toast: () => {} },
      permissions: { has: () => true, onChange: () => () => {} },
    } as unknown as Parameters<typeof IosSimPanel>[0]['host'];

    render(() => <IosSimPanel host={host} />);

    fireEvent.input(screen.getByTestId('ios-sim-udid-input'), {
      target: { value: 'invalid-udid' },
    });
    fireEvent.click(screen.getByTestId('ios-sim-attach-button'));
    expect(screen.getByTestId('ios-sim-error-banner').textContent).toBe(
      'error_invalid_udid'
    );

    fireEvent.input(screen.getByTestId('ios-sim-udid-input'), {
      target: { value: VALID_UDID },
    });
    fireEvent.click(screen.getByTestId('ios-sim-attach-button'));
    expect(screen.getByTestId('ios-sim-attached-badge').textContent).toBe(
      VALID_UDID.toUpperCase()
    );

    fireEvent.click(screen.getByTestId('ios-sim-takeover-toggle'));
    expect(screen.getByTestId('ios-sim-lock-badge').textContent).toBe(
      'ui_takeover_active'
    );

    fireEvent.click(screen.getByTestId('ios-sim-home-button'));
    expect(screen.getByTestId('ios-sim-error-banner').textContent).toBe(
      'error_executor_unavailable'
    );
    expect(screen.getAllByTestId('ios-sim-audit-entry')).toHaveLength(1);

    await testHost.deactivate();
  });
});
