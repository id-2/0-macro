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

export function parseColor(value: string): Rgba | null {
  return parseRgb(value) ?? parseHex(value) ?? parseOklch(value);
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
