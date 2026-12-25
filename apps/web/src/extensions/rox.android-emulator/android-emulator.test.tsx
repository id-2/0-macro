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
  resetAndroidEmuState,
  validateAvdName,
  validateEmulatorSerial,
} from './model';
import manifest from './rox-extension.json';
import { AndroidEmuPanel } from './views';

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
  resetAndroidEmuState();
  installTestUiKit();
});

afterEach(() => {
  cleanup();
  resetAndroidEmuState();
  resetExtensionUiKit();
});

describe('rox.android-emulator', () => {
  it('strictly refuses physical USB and TCP device serials and validates AVD names', () => {
    expect(validateEmulatorSerial('emulator-5554').ok).toBe(true);
    for (const bad of [
      'R58M123456A',
      '192.168.1.5:5555',
      'localhost:5555',
      'emulator-80',
      'emulator-abc',
      'emulator-5554;id',
    ]) {
      expect(validateEmulatorSerial(bad).ok).toBe(false);
    }
    expect(validateAvdName('Pixel_8_API_35').ok).toBe(true);
    expect(validateAvdName('../escape').ok).toBe(false);
    expect(validateAvdName('-bad').ok).toBe(false);
  });

  it('registers split panel, blocks physical serials in UI, and fails closed without runner', async () => {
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
    } as unknown as Parameters<typeof AndroidEmuPanel>[0]['host'];

    render(() => <AndroidEmuPanel host={host} />);

    fireEvent.input(screen.getByTestId('android-emu-serial-input'), {
      target: { value: 'R58M123456A' },
    });
    fireEvent.click(screen.getByTestId('android-emu-select-serial-button'));
    expect(screen.getByTestId('android-emu-error-banner').textContent).toBe(
      'error_physical_device_refused'
    );

    fireEvent.input(screen.getByTestId('android-emu-serial-input'), {
      target: { value: 'emulator-5554' },
    });
    fireEvent.click(screen.getByTestId('android-emu-select-serial-button'));
    expect(screen.getByTestId('android-emu-active-serial').textContent).toBe(
      'emulator-5554'
    );

    fireEvent.click(screen.getByTestId('android-emu-back-button'));
    expect(screen.getByTestId('android-emu-error-banner').textContent).toBe(
      'error_executor_unavailable'
    );
    expect(screen.getAllByTestId('android-emu-log-entry').length).toBe(2);

    await testHost.deactivate();
  });
});
