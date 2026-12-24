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
  auditVariantContrast,
  isSafeThemeTokenValue,
  isValidThemeTokenName,
  listLiquidGlassVariants,
} from './model';
import manifest from './rox-extension.json';
import { PreviewPage } from './views';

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
  return {
    Card: card,
    Panel: passThrough,
    Surface: passThrough,
    Button: passThrough,
    ButtonGroup: passThrough,
    Input: passThrough,
    InputGroup: passThrough,
    TextField: passThrough,
    Select: passThrough,
    Checkbox: passThrough,
    ToggleSwitch: passThrough,
    Slider: passThrough,
    Tabs: (props: {
      options?: Array<{ value: string; label: string }>;
      onChange?: (value: string) => void;
    }) => (
      <div role="tablist">
        <For each={props.options}>
          {(opt) => (
            <button
              type="button"
              role="tab"
              onClick={() => props.onChange?.(opt.value)}
            >
              {opt.label}
            </button>
          )}
        </For>
      </div>
    ),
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

describe('rox.theme-liquid-glass', () => {
  it('validates manifest tokens and WCAG AA >= 4.5:1 contrast on light and dark variants', () => {
    expect(manifest.manifestVersion).toBe('0.2');
    expect(manifest.execution.server).toBe(false);
    expect(manifest.permissions).toEqual([]);

    const variants = listLiquidGlassVariants();
    expect(variants.map((v) => v.id)).toEqual([
      'liquid-glass-light',
      'liquid-glass-dark',
    ]);
    expect(variants[0]?.appearance).toBe('light');
    expect(variants[1]?.appearance).toBe('dark');

    for (const variant of variants) {
      for (const [name, value] of Object.entries(variant.tokens)) {
        expect(isValidThemeTokenName(name)).toBe(true);
        expect(isSafeThemeTokenValue(value)).toBe(true);
      }
      const report = auditVariantContrast(variant);
      expect(report.length).toBeGreaterThanOrEqual(10);
      for (const row of report) {
        expect(row.ratio).toBeGreaterThanOrEqual(4.5);
        expect(row.passesAa).toBe(true);
      }
    }

    expect(isSafeThemeTokenValue('url(https://evil.example/a.png)')).toBe(
      false
    );
    expect(isSafeThemeTokenValue('expression(alert(1))')).toBe(false);
    expect(isSafeThemeTokenValue('@import "x.css"')).toBe(false);
    expect(isSafeThemeTokenValue('javascript:alert(1)')).toBe(false);
    expect(isSafeThemeTokenValue('#fff; color: red')).toBe(false);
    expect(isSafeThemeTokenValue('#fff { }')).toBe(false);
  });

  it('activates cleanly and renders interactive light/dark preview', async () => {
    const th = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: mod,
    });
    await th.activate();
    expect(th.registrations().theme).toBe(2);
    expect(th.registrations().settingsPage).toBe(1);

    const saved = new Map<string, unknown>();
    const fakeHost = {
      context: { signal: new AbortController().signal },
      settings: {
        get: (key: string) => saved.get(key) ?? 'liquid-glass-dark',
        set: async (key: string, val: unknown) => {
          saved.set(key, val);
        },
        onChange: () => () => {},
      },
      ui: { t: (key: string) => key },
    } as never;

    render(() => <PreviewPage host={fakeHost} />);
    expect(screen.getByTestId('liquid-glass-aa-status').textContent).toBe(
      'ui_aa_pass'
    );
    fireEvent.click(screen.getByRole('tab', { name: 'theme_light_label' }));
    expect(saved.get('default-variant')).toBe('liquid-glass-light');

    await th.deactivate();
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
  });
});
