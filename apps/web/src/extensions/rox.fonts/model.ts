// Typography presets, validation, and styleSlot token builder for `rox.fonts`.
import type { CssTokenName, Host } from '@rox-one/extension-sdk';

export const FONT_ALLOWED_TOKENS = [
  '--rox-chat-font-family',
  '--rox-chat-font-size',
  '--rox-chat-line-height',
  '--rox-chat-mono-family',
] as const satisfies readonly CssTokenName[];

export const FONT_FAMILY_PRESETS = {
  system:
    '-apple-system, BlinkMacSystemFont, "Inter Variable", "Helvetica Neue", Arial, sans-serif',
  inter: '"Inter Variable", Inter, "Helvetica Neue", Arial, sans-serif',
  serif:
    '"Playfair Display Variable", Georgia, Cambria, "Times New Roman", serif',
  rounded: '"SF Pro Rounded", "Inter Variable", Arial, sans-serif',
} as const;

export const MONO_FAMILY_PRESETS = {
  'roboto-mono': '"Roboto Mono Variable", "SFMono-Regular", Menlo, monospace',
  'jetbrains-mono': '"JetBrains Mono", "Fira Code", Menlo, monospace',
  'ibm-plex-mono': '"IBM Plex Mono", Menlo, Consolas, monospace',
  'system-mono': 'ui-monospace, SFMono-Regular, Menlo, Monaco, monospace',
} as const;

export type FontFamilyKey = keyof typeof FONT_FAMILY_PRESETS;
export type MonoFamilyKey = keyof typeof MONO_FAMILY_PRESETS;

export interface FontsSettings {
  readonly fontFamily: FontFamilyKey;
  readonly monoFamily: MonoFamilyKey;
  readonly fontSizePx: number;
  readonly lineHeight: number;
}

export const DEFAULT_FONTS_SETTINGS: FontsSettings = {
  fontFamily: 'system',
  monoFamily: 'roboto-mono',
  fontSizePx: 15,
  lineHeight: 1.5,
};

export function isSafeFontCssValue(value: string): boolean {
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

function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, value));
}

export function normalizeFontsSettings(
  raw: Readonly<Record<string, unknown>>
): FontsSettings {
  const rawFamily = raw['font-family'];
  const fontFamily: FontFamilyKey =
    typeof rawFamily === 'string' && rawFamily in FONT_FAMILY_PRESETS
      ? (rawFamily as FontFamilyKey)
      : DEFAULT_FONTS_SETTINGS.fontFamily;
  const rawMono = raw['mono-family'];
  const monoFamily: MonoFamilyKey =
    typeof rawMono === 'string' && rawMono in MONO_FAMILY_PRESETS
      ? (rawMono as MonoFamilyKey)
      : DEFAULT_FONTS_SETTINGS.monoFamily;
  const rawSize = raw['font-size-px'];
  const fontSizePx =
    typeof rawSize === 'number' && Number.isFinite(rawSize)
      ? Math.round(clamp(rawSize, 12, 20))
      : DEFAULT_FONTS_SETTINGS.fontSizePx;
  const rawLineHeight = raw['line-height'];
  const lineHeight =
    typeof rawLineHeight === 'number' && Number.isFinite(rawLineHeight)
      ? Math.round(clamp(rawLineHeight, 1.2, 2.0) * 100) / 100
      : DEFAULT_FONTS_SETTINGS.lineHeight;
  return { fontFamily, monoFamily, fontSizePx, lineHeight };
}

export function readFontsSettings(host: Host): FontsSettings {
  return normalizeFontsSettings({
    'font-family': host.settings.get('font-family'),
    'mono-family': host.settings.get('mono-family'),
    'font-size-px': host.settings.get('font-size-px'),
    'line-height': host.settings.get('line-height'),
  });
}

export function buildTypographyTokens(
  settings: FontsSettings
): Partial<Record<CssTokenName, string>> {
  const candidate: Record<(typeof FONT_ALLOWED_TOKENS)[number], string> = {
    '--rox-chat-font-family': FONT_FAMILY_PRESETS[settings.fontFamily],
    '--rox-chat-font-size': `${settings.fontSizePx}px`,
    '--rox-chat-line-height': `${settings.lineHeight}`,
    '--rox-chat-mono-family': MONO_FAMILY_PRESETS[settings.monoFamily],
  };
  for (const [name, value] of Object.entries(candidate)) {
    if (!isSafeFontCssValue(value)) {
      throw new Error(`Unsafe CSS value for ${name}`);
    }
  }
  return candidate;
}
