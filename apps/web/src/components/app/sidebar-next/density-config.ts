import type { SidebarDensity } from './use-sidebar-prefs';

export type LeftDensitySpec = {
  /** Rail width in pixels. */
  readonly width: number;
  /** Icon size in pixels. */
  readonly icon: number;
  /** Label font size in pixels (0 hides labels). */
  readonly labelSize: number;
  /** Nav button height/width in pixels. */
  readonly itemSize: number;
  /** Gap between icon and label in pixels. */
  readonly labelGap: number;
  /** Vertical gap between items in pixels. */
  readonly gap: number;
  readonly showLabel: boolean;
};

export type TopDensityLayout = 'stack' | 'inline' | 'icon-only';

export type TopDensitySpec = {
  /** Top bar height in pixels. */
  readonly height: number;
  /** Item arrangement: stacked icon/label, inline row, or icon-only. */
  readonly layout: TopDensityLayout;
  /** Icon size in pixels. */
  readonly icon: number;
  /** Label font size in pixels (0 hides labels). */
  readonly labelSize: number;
  /** Horizontal button padding in pixels. */
  readonly paddingX: number;
  /** Gap between icon and label in pixels. */
  readonly gap: number;
  readonly showLabel: boolean;
};

export const DEFAULT_DENSITY: SidebarDensity = 'C';

/**
 * Left vertical rail density presets (A comfort -> E icon-only).
 */
export const LEFT_DENS: Record<SidebarDensity, LeftDensitySpec> = {
  A: {
    width: 72,
    icon: 20,
    labelSize: 10,
    itemSize: 44,
    labelGap: 2,
    gap: 6,
    showLabel: true,
  },
  B: {
    width: 64,
    icon: 18,
    labelSize: 9,
    itemSize: 40,
    labelGap: 2,
    gap: 4,
    showLabel: true,
  },
  C: {
    width: 56,
    icon: 18,
    labelSize: 8,
    itemSize: 40,
    labelGap: 2,
    gap: 4,
    showLabel: true,
  },
  D: {
    width: 52,
    icon: 16,
    labelSize: 7.5,
    itemSize: 36,
    labelGap: 2,
    gap: 2,
    showLabel: true,
  },
  E: {
    width: 48,
    icon: 18,
    labelSize: 0,
    itemSize: 36,
    labelGap: 2,
    gap: 2,
    showLabel: false,
  },
};

/**
 * Top horizontal navigation bar density presets (A comfort -> E icon-only).
 */
export const TOP_DENS: Record<SidebarDensity, TopDensitySpec> = {
  A: {
    height: 58,
    layout: 'stack',
    icon: 18,
    labelSize: 10,
    paddingX: 10,
    gap: 2,
    showLabel: true,
  },
  B: {
    height: 50,
    layout: 'stack',
    icon: 16,
    labelSize: 9,
    paddingX: 8,
    gap: 2,
    showLabel: true,
  },
  C: {
    height: 44,
    layout: 'inline',
    icon: 15,
    labelSize: 11.5,
    paddingX: 10,
    gap: 6,
    showLabel: true,
  },
  D: {
    height: 38,
    layout: 'inline',
    icon: 14,
    labelSize: 10.5,
    paddingX: 8,
    gap: 4,
    showLabel: true,
  },
  E: {
    height: 42,
    layout: 'icon-only',
    icon: 17,
    labelSize: 0,
    paddingX: 8,
    gap: 0,
    showLabel: false,
  },
};

export function getLeftDensity(density?: SidebarDensity): LeftDensitySpec {
  return LEFT_DENS[density ?? DEFAULT_DENSITY];
}

export function getTopDensity(density?: SidebarDensity): TopDensitySpec {
  return TOP_DENS[density ?? DEFAULT_DENSITY];
}
