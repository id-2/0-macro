import type { ExtensionManifest } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, render, screen } from '@solidjs/testing-library';
import type { JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import mod from './index';
import {
  auditOceanDarkContrast,
  getOceanDarkTheme,
  isSafeOceanTokenValue,
  isValidOceanTokenName,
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

describe('rox.theme-ocean-dark', () => {
  it('validates manifest tokens and WCAG AA >= 4.5:1 contrast ratios', () => {
    expect(manifest.manifestVersion).toBe('0.2');
    expect(manifest.execution.server).toBe(false);
    expect(manifest.permissions).toEqual([]);

    const theme = getOceanDarkTheme();
    expect(theme.id).toBe('ocean-dark');
    expect(theme.appearance).toBe('dark');

    for (const [name, value] of Object.entries(theme.tokens)) {
      expect(isValidOceanTokenName(name)).toBe(true);
      expect(isSafeOceanTokenValue(value)).toBe(true);
    }

    const report = auditOceanDarkContrast();
    expect(report.length).toBeGreaterThanOrEqual(10);
    for (const row of report) {
      expect(row.ratio).toBeGreaterThanOrEqual(4.5);
      expect(row.passesAa).toBe(true);
    }

    expect(isSafeOceanTokenValue('url(https://evil.example/bg.png)')).toBe(
      false
    );
    expect(isSafeOceanTokenValue('expression(1)')).toBe(false);
    expect(isSafeOceanTokenValue('#061621;')).toBe(false);
  });

  it('activates cleanly and renders the preview page', async () => {
    const th = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: mod,
    });
    await th.activate();
    expect(th.registrations().theme).toBe(1);
    expect(th.registrations().settingsPage).toBe(1);

    const fakeHost = {
      context: { signal: new AbortController().signal },
      ui: { t: (key: string) => key },
    } as never;

    render(() => <PreviewPage host={fakeHost} />);
    expect(screen.getByTestId('ocean-dark-aa-status').textContent).toBe(
      'ui_aa_pass'
    );
    expect(screen.getByTestId('ocean-dark-sample').textContent).toContain(
      'theme_ocean_dark_label'
    );

    await th.deactivate();
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
  });
});
