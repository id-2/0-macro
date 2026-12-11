import {
  createTestHost,
  type ExtensionManifest,
} from '@macro-inc/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import {
  auditThemeContrast,
  contrastRatio,
  isThemeV3,
  type ThemeV3,
} from './contrast';
import mod, { activeListenerCount, previewController } from './index';
import { PreviewController, type ThemeEnvironment } from './preview-controller';
import prevMod from './previous/index';
import prevManifest from './previous/rox-extension.json';
import manifest from './rox-extension.json';

const lowContrastTheme: ThemeV3 = {
  id: 'low-contrast',
  name: 'Low Contrast Fixture',
  mode: 'light',
  tokens: {
    'surface-0': '#ffffff',
    'content-0': '#aaaaaa', // ~2.32:1 against #ffffff -> fails AA 4.5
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

describe('B07 rox.theme-check', () => {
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

    // OKLCH tokens convert and pass WCAG AA
    const okAudit = auditThemeContrast(paperTheme, 'aa-45', false);
    expect(okAudit.problems).toHaveLength(0);
    expect(okAudit.results[0]?.ratio).toBeGreaterThan(10);
  });

  it('negative: invalid ThemeV3 fails validation and leaves live tokens unchanged; second owner cannot hijack preview', () => {
    const env: ThemeEnvironment = {
      currentThemeId: 'macro-dark',
      liveMode: 'dark',
      liveTokens: { 'surface-0': '#111111', 'content-0': '#eeeeee' },
      persisted: {
        'macro-selected-theme': 'macro-dark',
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

    // Owner conflict check
    ctrl.beginPreview('panel-1', paperTheme, env);
    expect(() => ctrl.endPreview('panel-2')).toThrowError(/owned by panel-1/);
    ctrl.endPreview('panel-1');
    expect(env.liveTokens['surface-0']).toBe('#111111');
  });

  it('cleanup & diagnose: closing preview or disabling extension restores exact original settings and leaves 0 registrations', async () => {
    const env: ThemeEnvironment = {
      currentThemeId: 'macro-dark',
      liveMode: 'dark',
      liveTokens: { 'surface-0': '#111111', 'content-0': '#eeeeee' },
      persisted: {
        'macro-selected-theme': 'macro-dark',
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
    expect(env.currentThemeId).toBe('macro-dark');
    expect(env.persisted).toEqual({
      'macro-selected-theme': 'macro-dark',
      'html-color-theme': '#111111',
    });

    // Diagnose notices active preview
    const diag = await mod.diagnose!({} as never);
    expect(diag).toEqual([
      { code: 'preview_active', messageKey: 'diag_preview_stuck' },
    ]);

    // Disabling extension forces restore of live tokens and clears listeners/registrations
    await th.deactivate();
    expect(env.liveMode).toBe('dark');
    expect(env.liveTokens).toEqual({
      'surface-0': '#111111',
      'content-0': '#eeeeee',
    });
    expect(env.currentThemeId).toBe('macro-dark');
    expect(env.persisted).toEqual({
      'macro-selected-theme': 'macro-dark',
      'html-color-theme': '#111111',
    });
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
    expect(await mod.diagnose!({} as never)).toEqual([]);

    // Rollback to 0.1.0 works cleanly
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
