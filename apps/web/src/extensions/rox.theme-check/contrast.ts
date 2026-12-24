// WCAG contrast ratio calculator and Rox ThemeV3 validator.
// `composite`, `luminance`, and `contrastRatio` adapted from get-bb/bb
// plugins/theme-preview/theme-utils.ts (MIT, Copyright (c) 2026 Michael Yong).
// Extended with OKLCH and Hex parsing for Rox ThemeV3 semantic tokens.

export type Rgba = readonly [number, number, number, number];

export interface ThemeV3 {
  readonly id: string;
  readonly name: string;
  readonly mode: 'light' | 'dark';
  readonly tokens: Readonly<Record<string, string>>;
}

export interface TokenPairSpec {
  readonly id: string;
  readonly foreground: string;
  readonly background: string;
  readonly largeText?: boolean;
}

export interface ContrastCheckResult {
  readonly pairId: string;
  readonly foregroundToken: string;
  readonly backgroundToken: string;
  readonly foregroundValue: string;
  readonly backgroundValue: string;
  readonly ratio: number | null;
  readonly required: number;
  readonly pass: boolean;
  readonly error?: 'color_unparsed';
}

export const STANDARD_ROX_PAIRS: readonly TokenPairSpec[] = [
  {
    id: 'content-0/surface-0',
    foreground: 'content-0',
    background: 'surface-0',
  },
  {
    id: 'content-1/surface-1',
    foreground: 'content-1',
    background: 'surface-1',
  },
  {
    id: 'content-muted/surface-0',
    foreground: 'content-muted',
    background: 'surface-0',
  },
  { id: 'accent-fg/accent', foreground: 'accent-fg', background: 'accent' },
  { id: 'input-fg/input', foreground: 'input-fg', background: 'input' },
  { id: 'message-fg/message', foreground: 'message-fg', background: 'message' },
  {
    id: 'heading/surface-0',
    foreground: 'content-0',
    background: 'surface-0',
    largeText: true,
  },
];

export const REQUIRED_THEME_V3_TOKENS = ['surface-0', 'content-0'] as const;

function clampByte(n: number): number {
  return Math.max(0, Math.min(255, n));
}

function parseChannel(value: string): number {
  const trimmed = value.trim();
  return trimmed.endsWith('%')
    ? Number.parseFloat(trimmed) * 2.55
    : Number.parseFloat(trimmed);
}

function parseAlpha(value: string | undefined): number {
  if (value === undefined) return 1;
  const trimmed = value.trim();
  const parsed = trimmed.endsWith('%')
    ? Number.parseFloat(trimmed) / 100
    : Number.parseFloat(trimmed);
  return Math.max(0, Math.min(1, parsed));
}

function parseHex(value: string): Rgba | null {
  const m =
    /^#([0-9a-fA-F]{3}|[0-9a-fA-F]{4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/.exec(
      value.trim()
    );
  if (!m) return null;
  const h = m[1]!;
  if (h.length === 3 || h.length === 4) {
    const r = Number.parseInt(h[0]! + h[0]!, 16);
    const g = Number.parseInt(h[1]! + h[1]!, 16);
    const b = Number.parseInt(h[2]! + h[2]!, 16);
    const a = h.length === 4 ? Number.parseInt(h[3]! + h[3]!, 16) / 255 : 1;
    return [r, g, b, a];
  }
  const r = Number.parseInt(h.slice(0, 2), 16);
  const g = Number.parseInt(h.slice(2, 4), 16);
  const b = Number.parseInt(h.slice(4, 6), 16);
  const a = h.length === 8 ? Number.parseInt(h.slice(6, 8), 16) / 255 : 1;
  return [r, g, b, a];
}

function parseRgb(value: string): Rgba | null {
  const match = /^rgba?\(([^)]+)\)$/i.exec(value.trim());
  if (!match) return null;
  const body = match[1]!.replace(/\s*\/\s*/g, ',');
  const parts = body.includes(',') ? body.split(',') : body.trim().split(/\s+/);
  if (parts.length < 3 || parts.length > 4) return null;
  const channels: Rgba = [
    parseChannel(parts[0]!),
    parseChannel(parts[1]!),
    parseChannel(parts[2]!),
    parseAlpha(parts[3]),
  ];
  return channels.every(Number.isFinite) ? channels : null;
}

/** Converts CSS oklch(L C H [/ alpha]) into sRGB [0..255, 0..255, 0..255, alpha]. */
function parseOklch(value: string): Rgba | null {
  const match = /^oklch\(([^)]+)\)$/i.exec(value.trim());
  if (!match) return null;
  const [colorPart, alphaPart] = match[1]!.split('/');
  const parts = (colorPart ?? '').trim().split(/\s+/);
  if (parts.length !== 3) return null;
  const lRaw = parts[0]!;
  const l = lRaw.endsWith('%')
    ? Number.parseFloat(lRaw) / 100
    : Number.parseFloat(lRaw);
  const c = Number.parseFloat(parts[1]!);
  const hRaw = parts[2]!;
  const hDeg = hRaw === 'none' ? 0 : Number.parseFloat(hRaw);
  const alpha = parseAlpha(alphaPart);
  if (![l, c, hDeg, alpha].every(Number.isFinite)) return null;

  const hRad = (hDeg * Math.PI) / 180;
  const a = c * Math.cos(hRad);
  const b = c * Math.sin(hRad);

  const l_ = l + 0.3963377774 * a + 0.2158037573 * b;
  const m_ = l - 0.1055613458 * a - 0.0638541728 * b;
  const s_ = l - 0.0894841775 * a - 1.291485548 * b;

  const l3 = l_ * l_ * l_;
  const m3 = m_ * m_ * m_;
  const s3 = s_ * s_ * s_;

  const linR = +4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3;
  const linG = -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3;
  const linB = -0.0041960863 * l3 - 0.7034186147 * m3 + 1.707614701 * s3;

  const toSrgb = (x: number): number => {
    const clamped = Math.max(0, Math.min(1, x));
    const encoded =
      clamped <= 0.0031308
        ? 12.92 * clamped
        : 1.055 * clamped ** (1 / 2.4) - 0.055;
    return clampByte(Math.round(encoded * 255));
  };

  return [toSrgb(linR), toSrgb(linG), toSrgb(linB), alpha];
}

function parseColorSrgb(value: string): Rgba | null {
  const match = /^color\(srgb\s+([^)]+)\)$/i.exec(value.trim());
  if (!match) return null;
  const [colorPart, alphaPart] = match[1]!.split('/');
  const parts = (colorPart ?? '').trim().split(/\s+/);
  if (parts.length !== 3) return null;
  const channels = parts.map((p) => {
    const parsed = p.endsWith('%')
      ? Number.parseFloat(p) / 100
      : Number.parseFloat(p);
    return clampByte(Math.round(Math.max(0, Math.min(1, parsed)) * 255));
  });
  const alpha = parseAlpha(alphaPart);
  if (![...channels, alpha].every(Number.isFinite)) return null;
  return [channels[0]!, channels[1]!, channels[2]!, alpha];
}

export function parseColor(value: string): Rgba | null {
  return (
    parseRgb(value) ??
    parseHex(value) ??
    parseOklch(value) ??
    parseColorSrgb(value)
  );
}

export function rgbaToHex(color: Rgba): string {
  const toHex = (n: number) =>
    clampByte(Math.round(n)).toString(16).padStart(2, '0');
  return `#${toHex(color[0])}${toHex(color[1])}${toHex(color[2])}`;
}

export const LIVE_TOKEN_NAMES = [
  'surface-0',
  'surface-1',
  'surface-2',
  'content-0',
  'content-1',
  'content-muted',
  'accent',
  'accent-fg',
  'input',
  'input-fg',
  'message',
  'message-fg',
  'success',
  'warning',
  'failure',
  'edge-muted',
] as const;

const TOKEN_CSS_VAR_MAP: Readonly<Record<string, readonly string[]>> = {
  'surface-0': ['--color-surface-0', '--surface-0'],
  'surface-1': ['--color-surface-1', '--surface-1'],
  'surface-2': ['--color-surface-2', '--surface-2'],
  'content-0': ['--color-content-0', '--color-ink'],
  'content-1': ['--color-content-1', '--color-ink-muted'],
  'content-muted': ['--color-ink-muted', '--color-content-2'],
  accent: ['--color-accent'],
  'accent-fg': ['--color-accent-contrast', '--color-button-accent-ink'],
  input: ['--color-input-focus', '--color-input'],
  'input-fg': ['--color-ink', '--color-content-0'],
  message: ['--color-message', '--color-surface-1'],
  'message-fg': ['--color-ink', '--color-content-0'],
  success: ['--color-success'],
  warning: ['--color-warning'],
  failure: ['--color-failure'],
  'edge-muted': ['--color-edge-muted'],
};

const DEFAULT_FALLBACK_TOKENS: Readonly<Record<string, string>> = {
  'surface-0': '#fcfcfd',
  'surface-1': '#f1f3f6',
  'surface-2': '#e7ebf0',
  'content-0': '#1c2026',
  'content-1': '#3d4450',
  'content-muted': '#5b6370',
  accent: '#2f63d8',
  'accent-fg': '#ffffff',
  input: '#f8f9fb',
  'input-fg': '#1c2026',
  message: '#eff2f6',
  'message-fg': '#1c2026',
  success: '#1c7c4a',
  warning: '#9a6310',
  failure: '#c43232',
  'edge-muted': '#d8dee6',
};

export interface LiveThemeSnapshot {
  readonly theme: ThemeV3;
  readonly source: 'live' | 'fallback';
}

export function cssVarForToken(tokenName: string): string {
  return TOKEN_CSS_VAR_MAP[tokenName]?.[0] ?? `--color-${tokenName}`;
}

export function readLiveDocumentTheme(
  doc: Document | undefined = typeof document !== 'undefined'
    ? document
    : undefined
): LiveThemeSnapshot {
  const tokens: Record<string, string> = {};
  let resolvedLiveCount = 0;

  if (doc && typeof getComputedStyle === 'function') {
    const root = doc.documentElement;
    const style = getComputedStyle(root);
    for (const token of LIVE_TOKEN_NAMES) {
      const candidates = TOKEN_CSS_VAR_MAP[token] ?? [`--color-${token}`];
      let found = '';
      for (const varName of candidates) {
        const value = style.getPropertyValue(varName).trim();
        if (value && parseColor(value) !== null) {
          found = value;
          break;
        }
      }
      if (found) {
        tokens[token] = found;
        resolvedLiveCount += 1;
      } else {
        tokens[token] = DEFAULT_FALLBACK_TOKENS[token]!;
      }
    }

    const explicitMode = root.getAttribute('data-theme');
    const isDarkAttr =
      explicitMode === 'dark' || root.classList.contains('dark');
    const isLightAttr = explicitMode === 'light';
    const bgParsed = parseColor(tokens['surface-0']!);
    const mode: 'light' | 'dark' = isDarkAttr
      ? 'dark'
      : isLightAttr
        ? 'light'
        : bgParsed && luminance(bgParsed) < 0.4
          ? 'dark'
          : 'light';

    return {
      source: resolvedLiveCount > 0 ? 'live' : 'fallback',
      theme: {
        id: resolvedLiveCount > 0 ? `live-${mode}` : `fallback-${mode}`,
        name:
          resolvedLiveCount > 0
            ? `Active ${mode === 'dark' ? 'Dark' : 'Light'} Theme`
            : 'Rox Default Theme',
        mode,
        tokens,
      },
    };
  }

  return {
    source: 'fallback',
    theme: {
      id: 'fallback-light',
      name: 'Rox Default Theme',
      mode: 'light',
      tokens: { ...DEFAULT_FALLBACK_TOKENS },
    },
  };
}

export function applyPreviewTokensToRoot(
  root: HTMLElement | undefined,
  tokens: Readonly<Record<string, string>>
): Record<string, string> {
  const previous: Record<string, string> = {};
  if (!root) return previous;
  for (const [token, value] of Object.entries(tokens)) {
    const varName = cssVarForToken(token);
    previous[varName] = root.style.getPropertyValue(varName);
    root.style.setProperty(varName, value);
  }
  return previous;
}

export function restorePreviewTokensOnRoot(
  root: HTMLElement | undefined,
  previous: Readonly<Record<string, string>>
): void {
  if (!root) return;
  for (const [varName, value] of Object.entries(previous)) {
    if (value) {
      root.style.setProperty(varName, value);
    } else {
      root.style.removeProperty(varName);
    }
  }
}

export function composite(foreground: Rgba, background: Rgba): Rgba {
  const alpha = foreground[3] + background[3] * (1 - foreground[3]);
  if (alpha === 0) return [0, 0, 0, 0];
  return [
    (foreground[0] * foreground[3] +
      background[0] * background[3] * (1 - foreground[3])) /
      alpha,
    (foreground[1] * foreground[3] +
      background[1] * background[3] * (1 - foreground[3])) /
      alpha,
    (foreground[2] * foreground[3] +
      background[2] * background[3] * (1 - foreground[3])) /
      alpha,
    alpha,
  ];
}

export function luminance(color: Rgba): number {
  const linear = (channel: number) => {
    const normalized = channel / 255;
    return normalized <= 0.03928
      ? normalized / 12.92
      : ((normalized + 0.055) / 1.055) ** 2.4;
  };
  return (
    0.2126 * linear(color[0]) +
    0.7152 * linear(color[1]) +
    0.0722 * linear(color[2])
  );
}

export function contrastRatio(
  foregroundValue: string,
  backgroundValue: string,
  backdropValue = 'rgb(255, 255, 255)'
): number | null {
  const foreground = parseColor(foregroundValue);
  const background = parseColor(backgroundValue);
  const backdrop = parseColor(backdropValue);
  if (!foreground || !background || !backdrop) return null;
  const opaqueBackdrop =
    backdrop[3] < 1 ? composite(backdrop, [255, 255, 255, 1]) : backdrop;
  const paintedBackground = composite(background, opaqueBackdrop);
  const paintedForeground = composite(foreground, paintedBackground);
  const foregroundLuminance = luminance(paintedForeground);
  const backgroundLuminance = luminance(paintedBackground);
  return (
    (Math.max(foregroundLuminance, backgroundLuminance) + 0.05) /
    (Math.min(foregroundLuminance, backgroundLuminance) + 0.05)
  );
}

export function isThemeV3(candidate: unknown): candidate is ThemeV3 {
  if (!candidate || typeof candidate !== 'object') return false;
  const obj = candidate as Partial<ThemeV3>;
  if (typeof obj.id !== 'string' || obj.id.trim().length === 0) return false;
  if (typeof obj.name !== 'string' || obj.name.trim().length === 0)
    return false;
  if (obj.mode !== 'light' && obj.mode !== 'dark') return false;
  if (!obj.tokens || typeof obj.tokens !== 'object') return false;
  for (const [k, v] of Object.entries(obj.tokens)) {
    if (!k.trim() || typeof v !== 'string' || v.trim().length === 0)
      return false;
  }
  for (const req of REQUIRED_THEME_V3_TOKENS) {
    if (
      typeof obj.tokens[req] !== 'string' ||
      obj.tokens[req]!.trim().length === 0
    )
      return false;
  }
  return true;
}

export function thresholdNumber(setting: string, largeText = false): number {
  if (largeText) return setting === 'aaa-70' ? 4.5 : 3.0;
  return setting === 'aaa-70' ? 7.0 : 4.5;
}

export function auditThemeContrast(
  theme: ThemeV3,
  thresholdSetting: 'aa-45' | 'aaa-70' = 'aa-45',
  includeLargeText = true,
  pairs: readonly TokenPairSpec[] = STANDARD_ROX_PAIRS
): { results: ContrastCheckResult[]; problems: ContrastCheckResult[] } {
  const backdrop =
    theme.mode === 'dark' ? 'rgb(0, 0, 0)' : 'rgb(255, 255, 255)';
  const results: ContrastCheckResult[] = [];
  for (const pair of pairs) {
    if (pair.largeText && !includeLargeText) continue;
    const fg = theme.tokens[pair.foreground];
    const bg = theme.tokens[pair.background];
    if (fg === undefined || bg === undefined) continue;
    const raw = contrastRatio(fg, bg, backdrop);
    const ratio = raw === null ? null : Math.round(raw * 100) / 100;
    const required = thresholdNumber(thresholdSetting, Boolean(pair.largeText));
    const pass = ratio !== null && ratio >= required;
    results.push({
      pairId: pair.id,
      foregroundToken: pair.foreground,
      backgroundToken: pair.background,
      foregroundValue: fg,
      backgroundValue: bg,
      ratio,
      required,
      pass,
      ...(ratio === null ? { error: 'color_unparsed' as const } : {}),
    });
  }
  return { results, problems: results.filter((r) => !r.pass) };
}
