import type {
  ExtensionManifest,
  Host,
  StyleSlotHandler,
} from '@rox-one/extension-sdk';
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
  FONT_ALLOWED_TOKENS,
  isSafeFontCssValue,
  normalizeFontsSettings,
} from './model';
import manifest from './rox-extension.json';
import { SettingsPage } from './views';

function makeTestKit(): ExtensionUiKit {
  const passThrough = (props: {
    children?: JSX.Element;
    class?: string;
    style?: JSX.CSSProperties;
    'data-testid'?: string;
  }) => (
    <div
      class={props.class}
      style={props.style}
      data-testid={props['data-testid']}
    >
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
      Trigger: passThrough,
      Value: passThrough,
      Icon: passThrough,
      Content: passThrough,
      Listbox: passThrough,
    }
  );
  const slider = Object.assign(
    (props: {
      'aria-label'?: string;
      minValue?: number;
      maxValue?: number;
      step?: number;
      value?: number[];
      onChange?: (values: number[]) => void;
    }) => (
      <input
        type="range"
        aria-label={props['aria-label']}
        min={props.minValue}
        max={props.maxValue}
        step={props.step}
        value={props.value?.[0] ?? 15}
        onInput={(event) =>
          props.onChange?.([Number(event.currentTarget.value)])
        }
      />
    ),
    {
      Label: passThrough,
      ValueLabel: passThrough,
      Track: passThrough,
      Fill: passThrough,
      Thumb: passThrough,
      Input: passThrough,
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
    ToggleSwitch: passThrough,
    Slider: slider,
    Tabs: passThrough,
    TabSelector: passThrough,
    Dialog: passThrough,
    ConfirmDialog: passThrough,
    Dropdown: passThrough,
    Tooltip: passThrough,
    HoverCard: passThrough,
    Badge: passThrough,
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

describe('rox.fonts', () => {
  it('emits only safe allowlisted typography tokens and clamps out-of-range values', async () => {
    expect(manifest.manifestVersion).toBe('0.2');
    expect(manifest.execution.server).toBe(false);
    expect(manifest.permissions).toEqual([]);

    const slot = manifest.contributions.find((c) => c.kind === 'styleSlot');
    expect(slot?.allowedTokens).toEqual([...FONT_ALLOWED_TOKENS]);
    expect('tokens' in (slot ?? {})).toBe(false);

    const handler = mod.handlers['chatTypographyStyles'] as StyleSlotHandler;
    const fakeHost = {
      settings: {
        get: (key: string) =>
          ({
            'font-family': 'serif',
            'mono-family': 'jetbrains-mono',
            'font-size-px': 99,
            'line-height': 0.5,
          })[key],
      },
    } as unknown as Host;

    const tokens = handler(fakeHost, { slot: 'chat-surface' });
    const allowSet = new Set<string>(FONT_ALLOWED_TOKENS);
    for (const [name, value] of Object.entries(tokens)) {
      expect(allowSet.has(name)).toBe(true);
      expect(typeof value).toBe('string');
      expect(isSafeFontCssValue(value as string)).toBe(true);
    }
    expect(tokens['--rox-chat-font-size']).toBe('20px');
    expect(tokens['--rox-chat-line-height']).toBe('1.2');
    expect(isSafeFontCssValue('url(https://evil.example/font.woff2)')).toBe(
      false
    );
    expect(normalizeFontsSettings({ 'font-family': 'bad' }).fontFamily).toBe(
      'system'
    );

    const th = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: mod,
    });
    await th.activate();
    expect(th.registrations().styleSlot).toBe(1);
    expect(th.registrations().settingsPage).toBe(1);
    await th.deactivate();
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
  });

  it('updates typography settings from Select and Slider controls', () => {
    const store = new Map<string, unknown>();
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

    render(() => <SettingsPage host={fakeHost} />);
    fireEvent.change(screen.getByLabelText('setting_font-family_label'), {
      target: { value: 'inter' },
    });
    fireEvent.input(screen.getByLabelText('setting_font-size-px_label'), {
      target: { value: '17' },
    });
    expect(store.get('font-family')).toBe('inter');
    expect(store.get('font-size-px')).toBe(17);
    expect(screen.getByTestId('fonts-preview-box').textContent).toContain(
      'ui_preview_prose'
    );
  });
});
