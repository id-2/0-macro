import type { Host } from '@rox-one/extension-sdk';
import {
  createTestHost,
  type ExtensionManifest,
} from '@rox-one/extension-sdk/testing';
import {
  getExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { fireEvent, render } from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  auditThemeContrast,
  contrastRatio,
  isThemeV3,
  readLiveDocumentTheme,
  type ThemeV3,
} from './contrast';
import mod, { activeListenerCount, previewController } from './index';
import { PreviewController, type ThemeEnvironment } from './preview-controller';
import prevMod from './previous/index';
import prevManifest from './previous/rox-extension.json';
import manifest from './rox-extension.json';
import { ThemeCheckPanel } from './views';

const lowContrastTheme: ThemeV3 = {
  id: 'low-contrast',
  name: 'Low Contrast Fixture',
  mode: 'light',
  tokens: {
    'surface-0': '#ffffff',
    'content-0': '#aaaaaa',
    'surface-1': 'oklch(0.95 0.01 250)',
    'content-1': 'oklch(0.2 0.01 250)',
  },
};

const paperTheme: ThemeV3 = {
  id: 'paper',
  name: 'Paper',
  mode: 'light',
  tokens: {
    'surface-0': 'oklch(0.98 0.01 90)',
    'content-0': 'oklch(0.2 0.01 90)',
  },
};

function installMockUiKit() {
  const base = getExtensionUiKit();
  const Card = Object.assign(
    (p: any) => (
      <div data-sdk="card" data-testid={p['data-testid']}>
        {p.children}
      </div>
    ),
    {
      Header: (p: any) => <div>{p.children}</div>,
      Body: (p: any) => <div>{p.children}</div>,
      Footer: (p: any) => <div>{p.children}</div>,
      Title: (p: any) => <strong>{p.children}</strong>,
      Description: (p: any) => <p>{p.children}</p>,
      Metadata: (p: any) => <span>{p.children}</span>,
      Actions: (p: any) => <div>{p.children}</div>,
    }
  );
  registerExtensionUiKit({
    ...base,
    Card,
    Badge: (p: any) => (
      <span
        data-sdk="badge"
        data-variant={p.variant}
        data-testid={p['data-testid']}
      >
        {p.children}
      </span>
    ),
    Button: (p: any) => (
      <button
        type="button"
        data-sdk="button"
        disabled={p.disabled}
        data-testid={p['data-testid']}
        onClick={p.onClick}
      >
        {p.children}
      </button>
    ),
    Input: (p: any) => (
      <input
        data-sdk="input"
        value={p.value ?? ''}
        placeholder={p.placeholder}
        aria-label={p['aria-label']}
        onInput={p.onInput}
      />
    ),
    Checkbox: Object.assign(
      (p: any) => (
        <input
          type="checkbox"
          data-sdk="checkbox"
          checked={Boolean(p.checked)}
          onChange={(e) => p.onChange?.(e.currentTarget.checked)}
        />
      ),
      {
        Control: () => null,
        Indicator: () => null,
        Label: (p: any) => <span>{p.children}</span>,
      }
    ),
    ToggleSwitch: (p: any) => (
      <input
        type="checkbox"
        role="switch"
        data-sdk="toggle"
        checked={Boolean(p.checked)}
        aria-label={p.label}
        onChange={(e) => p.onChange?.(e.currentTarget.checked)}
      />
    ),
    Slider: Object.assign(
      (p: any) => <div data-sdk="slider">{p.children}</div>,
      {
        Label: (p: any) => <span>{p.children}</span>,
        ValueLabel: () => null,
        Track: (p: any) => <div>{p.children}</div>,
        Fill: () => null,
        Thumb: (p: any) => <div>{p.children}</div>,
        Input: () => null,
      }
    ),
    ProgressPill: (p: any) => (
      <div role="progressbar" data-sdk="progress-pill">
        {p.label}
      </div>
    ),
    Tabs: (p: any) => (
      <div role="tablist" data-sdk="tabs" aria-label={p['aria-label']}>
        {(p.options ?? []).map((opt: any) => (
          <button
            type="button"
            role="tab"
            aria-selected={p.value === opt.value}
            onClick={() => p.onChange?.(opt.value)}
          >
            {opt.label}
          </button>
        ))}
      </div>
    ),
    Select: Object.assign(
      (p: any) => (
        <div data-sdk="select">
          {(p.options ?? []).map((opt: any) => (
            <button type="button" onClick={() => p.onChange?.(opt)}>
              {opt.label}
            </button>
          ))}
          {p.children}
        </div>
      ),
      {
        Trigger: (p: any) => <div>{p.children}</div>,
        Value: () => null,
        Icon: () => null,
        Content: () => null,
        Listbox: () => null,
      }
    ),
    EmptyStatePanel: (p: any) => (
      <div role="status" data-sdk="empty-state">
        {p.description}
      </div>
    ),
    ColorPicker: {
      Root: (p: any) => (
        <div
          data-sdk="color-picker"
          data-testid={p['data-testid']}
          data-value={p.value}
        >
          {p.children}
        </div>
      ),
      Preview: () => <div data-sdk="color-preview" />,
      Field: () => <div data-sdk="color-field" />,
      HueTrack: () => <div data-sdk="color-hue" />,
      Input: (p: any) => (
        <input data-sdk="color-input" aria-label={p['aria-label']} />
      ),
    },
  });
}

function fakeHost(): Host {
  return {
    context: {
      packageId: 'rox.theme-check',
      version: '0.1.3',
      profileId: 'p',
      installId: 'i',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      toast: () => {},
      t: (k) => k,
      openBeside: async () => {},
    },
    data: {} as unknown as Host['data'],
    storage: {
      get: async () => undefined,
      set: async () => ({ revision: 1 }),
      delete: async () => {},
      list: async () => [],
    },
    permissions: { has: () => true, onChange: () => () => {} },
    settings: {
      get: (k: string) =>
        (k === 'threshold' ? 'aa-45' : k === 'include-large-text') as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('B07 rox.theme-check', () => {
  beforeEach(() => installMockUiKit());
  afterEach(() => {
    resetExtensionUiKit();
    document.documentElement.style.removeProperty('--color-surface-0');
    document.documentElement.style.removeProperty('--color-content-0');
    document.documentElement.style.removeProperty('--color-accent');
  });

  it('acceptance §9: measures WCAG contrast on RGB/Hex/OKLCH tokens and flags low-contrast pairs without mutating main theme', () => {
    expect(contrastRatio('rgb(0, 0, 0)', 'rgb(255, 255, 255)')).toBeCloseTo(
      21,
      1
    );
    const { results, problems } = auditThemeContrast(
      lowContrastTheme,
      'aa-45',
      false
    );
    const pair = results.find((r) => r.pairId === 'content-0/surface-0');
    expect(pair).toBeDefined();
    expect(pair?.pass).toBe(false);
    expect(pair?.ratio).toBeLessThan(4.5);
    expect(problems.some((p) => p.pairId === 'content-0/surface-0')).toBe(true);

    const okAudit = auditThemeContrast(paperTheme, 'aa-45', false);
    expect(okAudit.problems).toHaveLength(0);
    expect(okAudit.results[0]?.ratio).toBeGreaterThan(10);
  });

  it('success: reads live document tokens and renders showcase, token sheet, and ColorPicker editor purely from ComponentProps', () => {
    document.documentElement.style.setProperty('--color-surface-0', '#ffffff');
    document.documentElement.style.setProperty('--color-content-0', '#111111');
    const live = readLiveDocumentTheme(document);
    expect(live.source).toBe('live');
    expect(live.theme.tokens['surface-0']).toBe('#ffffff');

    const view = render(() => ThemeCheckPanel({ host: fakeHost() }));
    expect(view.getByTestId('theme-ui-showcase')).toBeTruthy();
    fireEvent.click(view.getByRole('tab', { name: 'ui_tab_tokens' }));
    expect(
      view.container.querySelector('[data-section="token-sheet"]')
    ).toBeTruthy();
    fireEvent.click(view.getByRole('tab', { name: 'ui_tab_editor' }));
    expect(view.getByTestId('theme-color-picker')).toBeTruthy();
    view.unmount();
  });

  it('negative: invalid ThemeV3 fails validation and leaves live tokens unchanged; second owner cannot hijack preview', () => {
    const env: ThemeEnvironment = {
      currentThemeId: 'rox-dark',
      liveMode: 'dark',
      liveTokens: { 'surface-0': '#111111', 'content-0': '#eeeeee' },
      persisted: {
        'macro-selected-theme': 'rox-dark',
        'html-color-theme': '#111111',
      },
    };
    const invalidTheme = {
      id: 'broken',
      name: 'Broken',
      mode: 'light',
      tokens: { 'surface-0': '', 'content-0': '#000000' },
    };
    expect(isThemeV3(invalidTheme)).toBe(false);

    const ctrl = new PreviewController();
    expect(() => ctrl.beginPreview('panel-1', invalidTheme, env)).toThrowError(
      /ThemeV3/
    );
    expect(env.liveTokens['surface-0']).toBe('#111111');

    ctrl.beginPreview('panel-1', paperTheme, env);
    expect(() => ctrl.endPreview('panel-2')).toThrowError(/owned by panel-1/);
    ctrl.endPreview('panel-1');
    expect(env.liveTokens['surface-0']).toBe('#111111');
  });

  it('cleanup & diagnose: closing preview or disabling extension restores exact original settings and leaves 0 registrations', async () => {
    const env: ThemeEnvironment = {
      currentThemeId: 'rox-dark',
      liveMode: 'dark',
      liveTokens: { 'surface-0': '#111111', 'content-0': '#eeeeee' },
      persisted: {
        'macro-selected-theme': 'rox-dark',
        'html-color-theme': '#111111',
      },
    };
    const th = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: mod,
    });
    await th.activate();
    expect(th.registrations().panel).toBe(1);
    expect(activeListenerCount()).toBe(1);

    previewController.beginPreview('panel-1', paperTheme, env);
    expect(env.liveMode).toBe('light');
    expect(env.currentThemeId).toBe('rox-dark');
    expect(env.persisted).toEqual({
      'macro-selected-theme': 'rox-dark',
      'html-color-theme': '#111111',
    });

    const diag = await mod.diagnose!({} as never);
    expect(diag).toEqual([
      { code: 'preview_active', messageKey: 'diag_preview_stuck' },
    ]);

    await th.deactivate();
    expect(env.liveMode).toBe('dark');
    expect(env.liveTokens).toEqual({
      'surface-0': '#111111',
      'content-0': '#eeeeee',
    });
    expect(env.currentThemeId).toBe('rox-dark');
    expect(env.persisted).toEqual({
      'macro-selected-theme': 'rox-dark',
      'html-color-theme': '#111111',
    });
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
    expect(await mod.diagnose!({} as never)).toEqual([]);

    const thPrev = createTestHost({
      manifest: prevManifest as unknown as ExtensionManifest,
      module: prevMod,
    });
    await thPrev.activate();
    expect(thPrev.registrations().panel).toBe(1);
    await thPrev.deactivate();
    expect(Object.values(thPrev.registrations()).every((n) => n === 0)).toBe(
      true
    );
  });
});
