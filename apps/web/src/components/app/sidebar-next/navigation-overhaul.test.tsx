import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import { applySharedSidebarOrder } from '../mobile/mobile-dock-order';
import {
  DEFAULT_DENSITY,
  getLeftDensity,
  getTopDensity,
  LEFT_DENS,
  TOP_DENS,
} from './density-config';
import { NavGlyph, type NavIcon } from './nav-glyph';
import { getRuneGlyph, RUNE_GLYPHS } from './rune-glyphs';

const DummyOutlineIcon: NavIcon = (props) => (
  <svg data-testid="phosphor-outline" viewBox="0 0 24 24" {...props} />
);
const DummyFillIcon: NavIcon = (props) => (
  <svg data-testid="phosphor-fill" viewBox="0 0 24 24" {...props} />
);

const EXPECTED_RUNE_SLOTS = [
  'create',
  'search',
  'home',
  'activity',
  'channels',
  'notifications',
  'calendar',
  'tasks',
  'mail',
  'documents',
  'databases',
  'agents',
  'calls',
  'companies',
  'contacts',
  'reviews',
  'passwords',
  'external',
  'settings',
] as const;

describe('navigation overhaul density config', () => {
  it('defaults to density C', () => {
    expect(DEFAULT_DENSITY).toBe('C');
    expect(getLeftDensity()).toEqual(LEFT_DENS.C);
    expect(getTopDensity()).toEqual(TOP_DENS.C);
  });

  it('fits a whole icon and label inside each left rail button', () => {
    const verticalPadding = 4; // `p-0.5`
    const border = 2;
    const lineHeight = 1.25; // `leading-tight`
    for (const spec of Object.values(LEFT_DENS)) {
      const label = spec.showLabel
        ? spec.labelGap + spec.labelSize * lineHeight
        : 0;
      expect(spec.icon + label).toBeLessThanOrEqual(
        spec.itemSize - verticalPadding - border
      );
    }
  });

  it('defines exact LEFT_DENS A-E specs', () => {
    expect(LEFT_DENS.A).toMatchObject({
      width: 88,
      icon: 20,
      labelSize: 11,
      showLabel: true,
    });
    expect(LEFT_DENS.B).toMatchObject({
      width: 84,
      icon: 18,
      labelSize: 10.5,
      showLabel: true,
    });
    expect(LEFT_DENS.C).toMatchObject({
      width: 80,
      icon: 17,
      labelSize: 10,
      showLabel: true,
    });
    expect(LEFT_DENS.D).toMatchObject({
      width: 76,
      icon: 16,
      labelSize: 9.5,
      showLabel: true,
    });
    expect(LEFT_DENS.E).toMatchObject({
      width: 48,
      icon: 18,
      labelSize: 0,
      showLabel: false,
    });
  });

  it('defines exact TOP_DENS A-E specs', () => {
    expect(TOP_DENS.A).toMatchObject({
      height: 58,
      layout: 'stack',
      icon: 18,
      labelSize: 10,
      showLabel: true,
    });
    expect(TOP_DENS.B).toMatchObject({
      height: 50,
      layout: 'stack',
      icon: 16,
      labelSize: 9,
      showLabel: true,
    });
    expect(TOP_DENS.C).toMatchObject({
      height: 44,
      layout: 'inline',
      icon: 15,
      labelSize: 11.5,
      showLabel: true,
    });
    expect(TOP_DENS.D).toMatchObject({
      height: 38,
      layout: 'inline',
      icon: 14,
      labelSize: 10.5,
      showLabel: true,
    });
    expect(TOP_DENS.E).toMatchObject({
      height: 42,
      layout: 'icon-only',
      icon: 17,
      labelSize: 0,
      showLabel: false,
    });
  });
});

describe('Rune glyphs catalog and NavGlyph switching', () => {
  it('embeds real normal and fill SVG paths for all 19 Rox nav slots', () => {
    expect(Object.keys(RUNE_GLYPHS).sort()).toEqual(
      [...EXPECTED_RUNE_SLOTS].sort()
    );
    for (const slot of EXPECTED_RUNE_SLOTS) {
      const entry = getRuneGlyph(slot);
      expect(entry).toBeDefined();
      expect(entry?.normal.length).toBeGreaterThan(0);
      expect(entry?.fill.length).toBeGreaterThan(0);
      expect(entry?.normal[0].d.length).toBeGreaterThan(0);
      expect(entry?.fill[0].d.length).toBeGreaterThan(0);
    }
  });

  it('renders Rune SVG paths when iconSet is rune and falls back to Phosphor otherwise', () => {
    const runeView = render(() => (
      <NavGlyph
        icon={DummyOutlineIcon}
        iconActive={DummyFillIcon}
        itemId="home"
        iconSet="rune"
        filled
        class="size-5"
      />
    ));
    const runeRoot = runeView.container.firstElementChild as HTMLElement;
    expect(runeRoot.getAttribute('data-icon-set')).toBe('rune');
    expect(runeRoot.querySelectorAll('svg').length).toBe(2);
    expect(runeRoot.querySelectorAll('path').length).toBeGreaterThanOrEqual(2);
    runeView.unmount();

    const phosphorView = render(() => (
      <NavGlyph
        icon={DummyOutlineIcon}
        iconActive={DummyFillIcon}
        itemId="home"
        iconSet="phosphor"
        class="size-5"
      />
    ));
    const phosphorRoot = phosphorView.container
      .firstElementChild as HTMLElement;
    expect(phosphorRoot.getAttribute('data-icon-set')).toBe('phosphor');
    expect(phosphorView.getByTestId('phosphor-outline')).toBeTruthy();
    phosphorView.unmount();
  });

  it('falls back to Phosphor when a slot has no Rune glyph', () => {
    const view = render(() => (
      <NavGlyph
        icon={DummyOutlineIcon}
        iconActive={DummyFillIcon}
        itemId="unknown-slot"
        iconSet="rune"
        class="size-5"
      />
    ));
    const root = view.container.firstElementChild as HTMLElement;
    expect(root.getAttribute('data-icon-set')).toBe('phosphor');
    view.unmount();
  });
});

describe('applySharedSidebarOrder', () => {
  const defaults = ['home', 'calendar', 'mail', 'tasks', 'reviews'];

  it('returns defaults when shared order is empty', () => {
    expect(applySharedSidebarOrder([], defaults)).toEqual(defaults);
  });

  it('pins home first, deduplicates, drops unknown ids, and appends missing defaults', () => {
    expect(
      applySharedSidebarOrder(
        ['tasks', 'unknown', 'home', 'tasks', 'mail'],
        defaults
      )
    ).toEqual(['home', 'tasks', 'mail', 'calendar', 'reviews']);
  });
});
