// Safe CSS custom-property snippet validator and token builder for `rox.css-snippets`.
import type { CssTokenName, Host } from '@rox-one/extension-sdk';

export const SNIPPET_ALLOWED_TOKENS = [
  '--rox-chat-radius',
  '--rox-chat-density-gap',
  '--rox-ext-bubble-border',
  '--rox-ext-code-radius',
] as const satisfies readonly CssTokenName[];

export interface CssSnippetsSettings {
  readonly roundedBubbles: boolean;
  readonly compactDensity: boolean;
  readonly framedBubbles: boolean;
  readonly crispCodeRadius: boolean;
  readonly customRadius: string;
}

export const DEFAULT_SNIPPETS_SETTINGS: CssSnippetsSettings = {
  roundedBubbles: true,
  compactDensity: false,
  framedBubbles: true,
  crispCodeRadius: false,
  customRadius: '',
};

export interface SnippetDescriptor {
  readonly key:
    | 'rounded-bubbles'
    | 'compact-density'
    | 'framed-bubbles'
    | 'crisp-code-radius';
  readonly labelKey: string;
  readonly descriptionKey: string;
  readonly token: (typeof SNIPPET_ALLOWED_TOKENS)[number];
  readonly enabledValue: string;
  readonly disabledValue: string;
}

export const SNIPPET_DESCRIPTORS: readonly SnippetDescriptor[] = [
  {
    key: 'rounded-bubbles',
    labelKey: 'setting_rounded-bubbles_label',
    descriptionKey: 'snippet_rounded_desc',
    token: '--rox-chat-radius',
    enabledValue: '18px',
    disabledValue: '10px',
  },
  {
    key: 'compact-density',
    labelKey: 'setting_compact-density_label',
    descriptionKey: 'snippet_compact_desc',
    token: '--rox-chat-density-gap',
    enabledValue: '0.375rem',
    disabledValue: '0.75rem',
  },
  {
    key: 'framed-bubbles',
    labelKey: 'setting_framed-bubbles_label',
    descriptionKey: 'snippet_framed_desc',
    token: '--rox-ext-bubble-border',
    enabledValue: '1px solid var(--rox-edge)',
    disabledValue: '1px solid transparent',
  },
  {
    key: 'crisp-code-radius',
    labelKey: 'setting_crisp-code-radius_label',
    descriptionKey: 'snippet_code_desc',
    token: '--rox-ext-code-radius',
    enabledValue: '4px',
    disabledValue: '8px',
  },
];

export function isSafeSnippetValue(value: string): boolean {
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

export function normalizeSnippetsSettings(
  raw: Readonly<Record<string, unknown>>
): CssSnippetsSettings {
  const bool = (key: string, fallback: boolean): boolean =>
    typeof raw[key] === 'boolean' ? (raw[key] as boolean) : fallback;
  const rawCustom =
    typeof raw['custom-radius'] === 'string' ? raw['custom-radius'].trim() : '';
  return {
    roundedBubbles: bool(
      'rounded-bubbles',
      DEFAULT_SNIPPETS_SETTINGS.roundedBubbles
    ),
    compactDensity: bool(
      'compact-density',
      DEFAULT_SNIPPETS_SETTINGS.compactDensity
    ),
    framedBubbles: bool(
      'framed-bubbles',
      DEFAULT_SNIPPETS_SETTINGS.framedBubbles
    ),
    crispCodeRadius: bool(
      'crisp-code-radius',
      DEFAULT_SNIPPETS_SETTINGS.crispCodeRadius
    ),
    customRadius: rawCustom,
  };
}

export function readSnippetsSettings(host: Host): CssSnippetsSettings {
  return normalizeSnippetsSettings({
    'rounded-bubbles': host.settings.get('rounded-bubbles'),
    'compact-density': host.settings.get('compact-density'),
    'framed-bubbles': host.settings.get('framed-bubbles'),
    'crisp-code-radius': host.settings.get('crisp-code-radius'),
    'custom-radius': host.settings.get('custom-radius'),
  });
}

export function buildSnippetTokens(
  settings: CssSnippetsSettings
): Partial<Record<CssTokenName, string>> {
  const customValid =
    settings.customRadius.length > 0 &&
    isSafeSnippetValue(settings.customRadius);
  const tokens: Record<(typeof SNIPPET_ALLOWED_TOKENS)[number], string> = {
    '--rox-chat-radius': customValid
      ? settings.customRadius.trim()
      : settings.roundedBubbles
        ? '18px'
        : '10px',
    '--rox-chat-density-gap': settings.compactDensity ? '0.375rem' : '0.75rem',
    '--rox-ext-bubble-border': settings.framedBubbles
      ? '1px solid var(--rox-edge)'
      : '1px solid transparent',
    '--rox-ext-code-radius': settings.crispCodeRadius ? '4px' : '8px',
  };
  for (const [name, value] of Object.entries(tokens)) {
    if (!isSafeSnippetValue(value)) {
      throw new Error(`Unsafe CSS snippet value for ${name}`);
    }
  }
  return tokens;
}
