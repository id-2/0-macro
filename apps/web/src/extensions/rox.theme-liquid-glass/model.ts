// Contrast auditing and token validation helpers for `rox.theme-liquid-glass`.
import manifest from './rox-extension.json';

export type LiquidGlassVariantId = 'liquid-glass-light' | 'liquid-glass-dark';

export interface ThemeVariant {
  readonly id: LiquidGlassVariantId;
  readonly labelKey: string;
  readonly appearance: 'light' | 'dark';
  readonly tokens: Readonly<Record<string, string>>;
}

export interface ContrastPair {
  readonly id: string;
  readonly foreground: string;
  readonly background: string;
}

export interface ContrastReportRow {
  readonly id: string;
  readonly foreground: string;
  readonly background: string;
  readonly foregroundValue: string;
  readonly backgroundValue: string;
  readonly ratio: number;
  readonly passesAa: boolean;
}

export const CONTRAST_PAIRS: readonly ContrastPair[] = [
  {
    id: 'content-0/surface-0',
    foreground: '--rox-content-0',
    background: '--rox-surface-0',
  },
  {
    id: 'content-1/surface-1',
    foreground: '--rox-content-1',
    background: '--rox-surface-1',
  },
  {
    id: 'content-muted/surface-0',
    foreground: '--rox-content-muted',
    background: '--rox-surface-0',
  },
  {
    id: 'content-muted/surface-1',
    foreground: '--rox-content-muted',
    background: '--rox-surface-1',
  },
  {
    id: 'content-0/surface-2',
    foreground: '--rox-content-0',
    background: '--rox-surface-2',
  },
  {
    id: 'accent-fg/accent',
    foreground: '--rox-accent-fg',
    background: '--rox-accent',
  },
  {
    id: 'input-fg/input',
    foreground: '--rox-input-fg',
    background: '--rox-input',
  },
  {
    id: 'message-fg/message',
    foreground: '--rox-message-fg',
    background: '--rox-message',
  },
  {
    id: 'content-0/inline-code',
    foreground: '--rox-content-0',
    background: '--rox-inline-code',
  },
  {
    id: 'success/surface-0',
    foreground: '--rox-success',
    background: '--rox-surface-0',
  },
  {
    id: 'warning/surface-0',
    foreground: '--rox-warning',
    background: '--rox-surface-0',
  },
  {
    id: 'failure/surface-0',
    foreground: '--rox-failure',
    background: '--rox-surface-0',
  },
];

const THEME_TOKEN_RE = /^--rox-[a-z0-9-]{1,64}$/;

export function isValidThemeTokenName(name: string): boolean {
  return THEME_TOKEN_RE.test(name);
}

export function isSafeThemeTokenValue(value: string): boolean {
  const trimmed = value.trim();
  if (trimmed.length === 0 || trimmed.length > 128) return false;
  for (let i = 0; i < trimmed.length; i += 1) {
    const code = trimmed.charCodeAt(i);
    const ch = trimmed[i];
    if (code < 0x20 || code === 0x7f) return false;
    if (
      ch === ';' ||
      ch === '{' ||
      ch === '}' ||
      ch === '<' ||
      ch === '>' ||
      ch === '\\'
    ) {
      return false;
    }
  }
  const lower = trimmed.toLowerCase();
  return (
    !lower.includes('url(') &&
    !lower.includes('expression(') &&
    !lower.includes('@import') &&
    !lower.includes('javascript:')
  );
}

export function parseHexRgb(hex: string): readonly [number, number, number] {
  const match = /^#([0-9a-fA-F]{6})$/.exec(hex.trim());
  if (!match || !match[1]) {
    throw new Error(`Expected 6-digit hex color, received: ${hex}`);
  }
  const raw = match[1];
  return [
    Number.parseInt(raw.slice(0, 2), 16),
    Number.parseInt(raw.slice(2, 4), 16),
    Number.parseInt(raw.slice(4, 6), 16),
  ];
}

export function relativeLuminance(hex: string): number {
  const [r, g, b] = parseHexRgb(hex);
  const channel = (byte: number): number => {
    const s = byte / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
}

export function contrastRatio(foreground: string, background: string): number {
  const l1 = relativeLuminance(foreground);
  const l2 = relativeLuminance(background);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

export function listLiquidGlassVariants(): readonly ThemeVariant[] {
  return manifest.contributions
    .filter((entry) => entry.kind === 'theme')
    .map((entry) => ({
      id: entry.id as LiquidGlassVariantId,
      labelKey: entry.labelKey ?? '',
      appearance: (entry.appearance === 'light' ? 'light' : 'dark') as
        | 'light'
        | 'dark',
      tokens: (entry.tokens ?? {}) as Readonly<Record<string, string>>,
    }));
}

export function auditVariantContrast(
  variant: ThemeVariant
): readonly ContrastReportRow[] {
  return CONTRAST_PAIRS.map((pair) => {
    const foregroundValue = variant.tokens[pair.foreground] ?? '';
    const backgroundValue = variant.tokens[pair.background] ?? '';
    const rawRatio = contrastRatio(foregroundValue, backgroundValue);
    const ratio = Math.round(rawRatio * 100) / 100;
    return {
      id: pair.id,
      foreground: pair.foreground,
      background: pair.background,
      foregroundValue,
      backgroundValue,
      ratio,
      passesAa: rawRatio >= 4.5,
    };
  });
}

export function normalizeVariantId(raw: unknown): LiquidGlassVariantId {
  return raw === 'liquid-glass-light'
    ? 'liquid-glass-light'
    : 'liquid-glass-dark';
}
