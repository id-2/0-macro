import type { ExtensionManifest } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import mod from './index';
import {
  badgeVariantForStyle,
  normalizeIconSettings,
  PROVIDER_QUALIFIERS,
  resolveProviderSpec,
} from './model';
import manifest from './rox-extension.json';
import { ProviderIconSlot, SettingsPage } from './views';

function makeTestKit(): ExtensionUiKit {
  const passThrough = (props: {
    children?: JSX.Element;
    class?: string;
    'data-testid'?: string;
  }) => (
    <div class={props.class} data-testid={props['data-testid']}>
      {props.children}
    </div>
  );
  const card = Object.assign(passThrough, {
    Header: passThrough,
    Title: passThrough,
    Description: passThrough,
    Body: passThrough,
    Footer: passThrough,
  });
  const select = Object.assign(
    (props: {
      options?: Array<{ value: string; label: string }>;
      'aria-label'?: string;
      onChange?: (opt: { value: string; label: string } | null) => void;
    }) => (
      <select
        aria-label={props['aria-label']}
        onChange={(event) => {
          const found =
            props.options?.find(
              (item) => item.value === event.currentTarget.value
            ) ?? null;
          props.onChange?.(found);
        }}
      >
        <For each={props.options}>
          {(opt) => <option value={opt.value}>{opt.label}</option>}
        </For>
      </select>
    ),
    {
      Trigger: passThrough,
      Value: passThrough,
      Icon: passThrough,
      Content: passThrough,
      Listbox: passThrough,
    }
  );
  return {
    Card: card,
    Panel: passThrough,
    Surface: passThrough,
    Button: passThrough,
    ButtonGroup: passThrough,
    Input: passThrough,
    InputGroup: passThrough,
    TextField: passThrough,
    Select: select,
    Checkbox: passThrough,
    ToggleSwitch: (props: {
      label?: string;
      checked?: boolean;
      onChange?: (checked: boolean) => void;
    }) => (
      <label>
        <input
          type="checkbox"
          checked={props.checked}
          onChange={(event) => props.onChange?.(event.currentTarget.checked)}
        />
        <span>{props.label}</span>
      </label>
    ),
    Slider: passThrough,
    Tabs: passThrough,
    TabSelector: passThrough,
    Dialog: passThrough,
    ConfirmDialog: passThrough,
    Dropdown: passThrough,
    Tooltip: passThrough,
    HoverCard: passThrough,
    Badge: (props: {
      children?: JSX.Element;
      'data-testid'?: string;
      'data-provider'?: string;
    }) => (
      <span
        data-testid={props['data-testid']}
        data-provider={props['data-provider']}
      >
        {props.children}
      </span>
    ),
    CountBadge: passThrough,
    ProgressRing: passThrough,
    ProgressPill: passThrough,
    Spinner: passThrough,
    Skeleton: {},
    EmptyStatePanel: passThrough,
    FileTree: {},
    ColorPicker: {},
    DatePicker: passThrough,
    CommandMenuShell: passThrough,
    ViewShell: passThrough,
    SplitPanel: passThrough,
    DiffView: {},
    QueryChart: passThrough,
    Kanban: passThrough,
    Gantt: {},
    CodeMirror: passThrough,
    LexicalMarkdown: passThrough,
    toast: {
      success: vi.fn(),
      failure: vi.fn(),
      alert: vi.fn(),
      loading: vi.fn(),
      promise: (v: unknown) => v,
      embed: vi.fn(),
      custom: vi.fn(),
      dismiss: vi.fn(),
      isNewest: () => false,
    },
  };
}

beforeEach(() => {
  registerExtensionUiKit(makeTestKit());
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.agent-icons', () => {
  it('declares exclusive provider-icon slot with the 4 custom qualifiers', async () => {
    expect(manifest.manifestVersion).toBe('0.2');
    expect(manifest.execution.server).toBe(false);
    expect(manifest.permissions).toEqual([]);
    const slot = manifest.contributions.find((c) => c.kind === 'slot');
    expect(slot?.slot).toBe('provider-icon');
    expect(slot?.mode).toBe('exclusive');
    expect(slot?.qualifiers).toEqual([...PROVIDER_QUALIFIERS]);

    const th = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: mod,
    });
    await th.activate();
    expect(th.registrations().slot).toBe(1);
    expect(th.registrations().settingsPage).toBe(1);
    await th.deactivate();
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
  });

  it('renders geometric inline SVG badges and reacts to customizer controls', () => {
    const store = new Map<string, unknown>([
      ['badge-style', 'outlined'],
      ['show-label', true],
      ['icon-size', 'md'],
    ]);
    const fakeHost = {
      context: { signal: new AbortController().signal },
      settings: {
        get: (key: string) => store.get(key),
        set: async (key: string, value: unknown) => {
          store.set(key, value);
        },
        onChange: () => () => {},
      },
      ui: { t: (key: string) => key },
    } as never;

    expect(resolveProviderSpec('gemini-custom').shortCode).toBe('GMN');
    expect(normalizeIconSettings({ 'badge-style': 'invalid' }).badgeStyle).toBe(
      'outlined'
    );
    expect(badgeVariantForStyle('filled')).toBe('accent');

    render(() => (
      <div>
        <ProviderIconSlot
          host={fakeHost}
          slot="provider-icon"
          props={{ provider: 'claude-custom' }}
        />
        <SettingsPage host={fakeHost} />
      </div>
    ));

    const icons = document.querySelectorAll('svg');
    expect(icons.length).toBeGreaterThanOrEqual(4);
    expect(screen.getByTestId('agent-icon-codex-custom').textContent).toContain(
      'CDX'
    );

    fireEvent.change(screen.getByLabelText('setting_badge-style_label'), {
      target: { value: 'filled' },
    });
    expect(store.get('badge-style')).toBe('filled');

    fireEvent.click(screen.getByLabelText('setting_show-label_label'));
    expect(store.get('show-label')).toBe(false);
  });
});
