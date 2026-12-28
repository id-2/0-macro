import { describe, expect, test } from 'vitest';
import { themes } from '../signals/themeSignals';
import { themeCssVars } from '../utils/themeCssVars';
import { isThemeV3 } from '../utils/themeValidation';
import {
  DEFAULT_THEMES,
  ROX_EXTENDED_THEMES,
  ROX_THEME_COLLECTIONS,
} from './index';
import { contrastRatio } from './rox-collections';

const REQUIRED_RAIL_TOKENS = [
  'rail-bg',
  'rail-ink',
  'rail-ink-muted',
  'rail-hover',
  'rail-pressed',
  'rail-active',
  'rail-active-ink',
  'rail-badge',
  'rail-badge-ink',
  'rail-create-bg',
  'rail-create-ink',
  'rail-edge',
] as const;

const HEX_COLOR_RE = /^#[0-9A-Fa-f]{6}([0-9A-Fa-f]{2})?$/;
const FORBIDDEN_BRAND_RE = new RegExp(['s', 'l', 'a', 'c', 'k'].join(''), 'i');

describe('Rox extended theme collections', () => {
  test('keeps the 14 default themes unchanged alongside 56 extended themes', () => {
    expect(DEFAULT_THEMES).toHaveLength(14);
    // The id is saved in people's settings, so it keeps the older name.
    expect(DEFAULT_THEMES[0]?.id).toBe('Macro Dark');
    expect(DEFAULT_THEMES[0]?.name).toBe('Rox Dark');
    expect(ROX_EXTENDED_THEMES).toHaveLength(56);

    const lightCount = ROX_EXTENDED_THEMES.filter(
      (theme) => theme.mode === 'light'
    ).length;
    const darkCount = ROX_EXTENDED_THEMES.filter(
      (theme) => theme.mode === 'dark'
    ).length;
    expect(lightCount).toBe(28);
    expect(darkCount).toBe(28);
  });

  test('groups all 56 themes into 4 collections with expected sizes', () => {
    expect(ROX_THEME_COLLECTIONS.map((col) => col.id)).toEqual([
      'monochrome',
      'accessibility',
      'signature',
      'classic',
    ]);

    const sizes = Object.fromEntries(
      ROX_THEME_COLLECTIONS.map((col) => [col.id, col.themes.length])
    );
    expect(sizes).toEqual({
      monochrome: 16,
      accessibility: 4,
      signature: 24,
      classic: 12,
    });
  });

  test('uses unique theme IDs across default and extended themes', () => {
    const allIds = [...DEFAULT_THEMES, ...ROX_EXTENDED_THEMES].map(
      (theme) => theme.id
    );
    expect(new Set(allIds).size).toBe(allIds.length);
  });

  test('contains zero forbidden legacy brand strings in metadata or tokens', () => {
    for (const collection of ROX_THEME_COLLECTIONS) {
      expect(collection.id).not.toMatch(FORBIDDEN_BRAND_RE);
      expect(collection.label).not.toMatch(FORBIDDEN_BRAND_RE);
      expect(collection.description).not.toMatch(FORBIDDEN_BRAND_RE);
    }

    for (const theme of ROX_EXTENDED_THEMES) {
      expect(theme.id).not.toMatch(FORBIDDEN_BRAND_RE);
      expect(theme.name).not.toMatch(FORBIDDEN_BRAND_RE);
      for (const [key, value] of Object.entries(theme.colorTokens)) {
        expect(key).not.toMatch(FORBIDDEN_BRAND_RE);
        expect(value).not.toMatch(FORBIDDEN_BRAND_RE);
      }
    }
  });

  test('passes ThemeV3 validation and defines all rail tokens with valid colors', () => {
    for (const theme of ROX_EXTENDED_THEMES) {
      expect(isThemeV3(theme)).toBe(true);
      expect(theme.version).toBe(3);

      for (const token of REQUIRED_RAIL_TOKENS) {
        const value = theme.colorTokens[token];
        expect(value).toBeDefined();
        expect(HEX_COLOR_RE.test(value ?? '')).toBe(true);
      }

      for (const token of [
        'page',
        'panel',
        'surface-0',
        'surface-1',
        'surface-2',
        'surface-3',
        'surface-4',
        'edge',
        'edge-muted',
        'accent',
        'hover',
        'active',
        'selected',
        'link',
      ] as const) {
        expect(HEX_COLOR_RE.test(theme.colorTokens[token] ?? '')).toBe(true);
      }
    }
  });

  test('meets WCAG AA (>= 4.5:1) contrast for primary inks on rail, panel, and surface-1', () => {
    for (const theme of ROX_EXTENDED_THEMES) {
      const railBg = theme.colorTokens['rail-bg'] ?? '';
      const railInk = theme.colorTokens['rail-ink'] ?? '';
      const panel = theme.colorTokens.panel ?? '';
      const surface1 = theme.colorTokens['surface-1'] ?? '';
      const primaryInk = theme.colorTokens['content-0'] ?? '';
      const accent = theme.colorTokens.accent ?? '';

      expect(contrastRatio(railInk, railBg)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(primaryInk, panel)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(primaryInk, surface1)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(accent, panel)).toBeGreaterThanOrEqual(
        theme.mode === 'dark' ? 4.0 : 3.5
      );
    }
  });

  test('registers all 56 extended themes in the live theme store and emits --color-rail-bg', () => {
    const registeredIds = new Set(themes().map((t) => t.id));
    for (const theme of ROX_EXTENDED_THEMES) {
      expect(registeredIds.has(theme.id)).toBe(true);
    }

    const sample = ROX_EXTENDED_THEMES[0];
    expect(sample).toBeDefined();
    if (sample) {
      const vars = themeCssVars(sample);
      expect(vars['--color-rail-bg']).toBeTruthy();
    }
  });
});
