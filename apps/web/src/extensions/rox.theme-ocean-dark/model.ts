// Contrast auditing and token validation helpers for `rox.theme-ocean-dark`.
import manifest from './rox-extension.json';

export interface OceanThemeDefinition {
  readonly id: 'ocean-dark';
  readonly labelKey: string;
  readonly appearance: 'dark';
  readonly tokens: Readonly<Record<string, string>>;
}

export interface OceanContrastRow {
  readonly id: string;
  readonly foreground: string;
  readonly background: string;
  readonly ratio: number;
  readonly passesAa: boolean;
}

const CONTRAST_PAIRS: ReadonlyArray<readonly [string, string, string]> = [
  ['content-0/surface-0', '--rox-content-0', '--rox-surface-0'],
  ['content-1/surface-1', '--rox-content-1', '--rox-surface-1'],
  ['content-muted/surface-0', '--rox-content-muted', '--rox-surface-0'],
  ['content-muted/surface-1', '--rox-content-muted', '--rox-surface-1'],
  ['content-0/surface-2', '--rox-content-0', '--rox-surface-2'],
  ['accent-fg/accent', '--rox-accent-fg', '--rox-accent'],
  ['input-fg/input', '--rox-input-fg', '--rox-input'],
  ['message-fg/message', '--rox-message-fg', '--rox-message'],
  ['content-0/inline-code', '--rox-content-0', '--rox-inline-code'],
  ['success/surface-0', '--rox-success', '--rox-surface-0'],
  ['warning/surface-0', '--rox-warning', '--rox-surface-0'],
  ['failure/surface-0', '--rox-failure', '--rox-surface-0'],
];

const THEME_TOKEN_RE = /^--rox-[a-z0-9-]{1,64}$/;

export function isValidOceanTokenName(name: string): boolean {
  return THEME_TOKEN_RE.test(name);
}

export function isSafeOceanTokenValue(value: string): boolean {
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

function parseHexRgb(hex: string): readonly [number, number, number] {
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
  return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
}

export function getOceanDarkTheme(): OceanThemeDefinition {
  const theme = manifest.contributions.find((entry) => entry.kind === 'theme');
  if (!theme) {
    throw new Error('Missing ocean-dark theme contribution');
  }
  return {
    id: 'ocean-dark',
    labelKey: theme.labelKey ?? '',
    appearance: 'dark',
    tokens: (theme.tokens ?? {}) as Readonly<Record<string, string>>,
  };
}

export function auditOceanDarkContrast(): readonly OceanContrastRow[] {
  const theme = getOceanDarkTheme();
  return CONTRAST_PAIRS.map(([id, foreground, background]) => {
    const rawRatio = contrastRatio(
      theme.tokens[foreground] ?? '',
      theme.tokens[background] ?? ''
    );
    return {
      id,
      foreground,
      background,
      ratio: Math.round(rawRatio * 100) / 100,
      passesAa: rawRatio >= 4.5,
    };
  });
}
