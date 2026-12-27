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
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import extModule from './index';
import {
  formatRemainingSeconds,
  setWakeLockManagerForTest,
  type WakeLockApiLike,
  WakeLockManager,
  type WakeLockSentinelLike,
} from './model';
import manifest from './rox-extension.json';
import { KeepAwakeSettingsPage, KeepAwakeStatusSlot } from './views';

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
  const SliderStub = Object.assign(
    (props: {
      minValue?: number;
      maxValue?: number;
      value?: number[];
      disabled?: boolean;
      'aria-label'?: string;
      'data-testid'?: string;
      onChange?: (vals: number[]) => void;
    }) => (
      <input
        type="range"
        min={props.minValue}
        max={props.maxValue}
        value={props.value?.[0] ?? 60}
        disabled={props.disabled}
        aria-label={props['aria-label']}
        data-testid={props['data-testid']}
        onInput={(event) =>
          props.onChange?.([Number(event.currentTarget.value)])
        }
      />
    ),
    {
      Label: Box,
      ValueLabel: () => null,
      Track: Box,
      Fill: () => null,
      Thumb: Box,
      Input: () => null,
    }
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
    Select: SelectStub,
    Slider: SliderStub,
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
  };
  registerExtensionUiKit(kit);
}

beforeEach(() => {
  vi.useFakeTimers();
  installTestUiKit();
});

afterEach(() => {
  cleanup();
  setWakeLockManagerForTest(undefined);
  vi.useRealTimers();
  resetExtensionUiKit();
});

describe('rox.keep-awake', () => {
  it('reports unsupported browsers honestly without faking an active lock', async () => {
    const manager = new WakeLockManager(() => undefined);
    setWakeLockManagerForTest(manager);
    expect(manager.readState().status).toBe('unsupported');
    const res = await manager.enable();
    expect(res.ok).toBe(false);
    expect(res.toastKey).toBe('ui_unsupported_toast');

    const host = {
      context: { signal: new AbortController().signal },
      settings: { get: () => undefined, onChange: () => () => {} },
      ui: { t: (k: string) => k, toast: () => {} },
    } as unknown as Parameters<typeof KeepAwakeSettingsPage>[0]['host'];
    render(() => <KeepAwakeSettingsPage host={host} />);
    expect(screen.getByTestId('keep-awake-unsupported-notice')).toBeTruthy();
  });

  it('acquires timed wake lock lease, ticks countdown, and releases on expiry and deactivate', async () => {
    const releaseSpy = vi.fn(async () => {});
    const sentinel: WakeLockSentinelLike = {
      release: releaseSpy,
      addEventListener: () => {},
      removeEventListener: () => {},
    };
    const api: WakeLockApiLike = {
      request: vi.fn(async () => sentinel),
    };
    let now = 1_000_000;
    const manager = new WakeLockManager(
      () => api,
      () => now
    );
    setWakeLockManagerForTest(manager);
    manager.setDurationMinutes(15);

    const testHost = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      webModule: extModule,
      side: 'web',
    });
    await testHost.activate();
    expect(testHost.registrations().slot).toBe(1);
    expect(testHost.registrations().command).toBe(1);
    expect(testHost.registrations().settingsPage).toBe(1);

    const host = {
      context: { signal: new AbortController().signal },
      settings: { get: () => undefined, onChange: () => () => {} },
      ui: { t: (k: string) => k, toast: () => {} },
    } as unknown as Parameters<typeof KeepAwakeSettingsPage>[0]['host'];
    render(() => (
      <div>
        <KeepAwakeStatusSlot host={host} slot="status-bar-item" props={{}} />
        <KeepAwakeSettingsPage host={host} />
      </div>
    ));

    fireEvent.click(screen.getByTestId('keep-awake-toggle-button'));
    await Promise.resolve();
    await Promise.resolve();
    expect(manager.readState().status).toBe('active');
    expect(formatRemainingSeconds(manager.readState().remainingSeconds)).toBe(
      '15:00'
    );

    now += 61_000;
    manager.tick();
    expect(formatRemainingSeconds(manager.readState().remainingSeconds)).toBe(
      '13:59'
    );

    now += 15 * 60 * 1000;
    manager.tick();
    await Promise.resolve();
    expect(releaseSpy).toHaveBeenCalledTimes(1);
    expect(manager.readState().status).toBe('off');

    await testHost.deactivate();
  });
});
