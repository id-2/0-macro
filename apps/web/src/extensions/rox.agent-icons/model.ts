// Provider icon metadata and settings normalization for `rox.agent-icons`.
import type { Host } from '@rox-one/extension-sdk';

export const PROVIDER_QUALIFIERS = [
  'acp-custom',
  'claude-custom',
  'codex-custom',
  'gemini-custom',
] as const;

export type CustomProviderId = (typeof PROVIDER_QUALIFIERS)[number];
export type IconBadgeStyle = 'outlined' | 'filled' | 'minimal';
export type IconGlyphSize = 'sm' | 'md' | 'lg';

export interface AgentIconsSettings {
  readonly badgeStyle: IconBadgeStyle;
  readonly showLabel: boolean;
  readonly iconSize: IconGlyphSize;
}

export interface ProviderBadgeSpec {
  readonly id: CustomProviderId;
  readonly shortCode: string;
  readonly labelKey: string;
}

export const PROVIDER_BADGE_SPECS: readonly ProviderBadgeSpec[] = [
  { id: 'acp-custom', shortCode: 'ACP', labelKey: 'provider_acp_custom' },
  {
    id: 'claude-custom',
    shortCode: 'CLD',
    labelKey: 'provider_claude_custom',
  },
  { id: 'codex-custom', shortCode: 'CDX', labelKey: 'provider_codex_custom' },
  {
    id: 'gemini-custom',
    shortCode: 'GMN',
    labelKey: 'provider_gemini_custom',
  },
];

export function resolveProviderSpec(provider: string): ProviderBadgeSpec {
  const normalized = provider.trim().toLowerCase();
  return (
    PROVIDER_BADGE_SPECS.find((item) => item.id === normalized) ?? {
      id: 'acp-custom',
      shortCode: normalized.slice(0, 3).toUpperCase() || 'AI',
      labelKey: 'provider_unknown_custom',
    }
  );
}

export function normalizeIconSettings(
  raw: Readonly<Record<string, unknown>>
): AgentIconsSettings {
  const badgeStyle: IconBadgeStyle =
    raw['badge-style'] === 'filled' || raw['badge-style'] === 'minimal'
      ? raw['badge-style']
      : 'outlined';
  const iconSize: IconGlyphSize =
    raw['icon-size'] === 'sm' || raw['icon-size'] === 'lg'
      ? raw['icon-size']
      : 'md';
  const showLabel =
    typeof raw['show-label'] === 'boolean' ? raw['show-label'] : true;
  return { badgeStyle, showLabel, iconSize };
}

export function readIconSettings(host: Host): AgentIconsSettings {
  return normalizeIconSettings({
    'badge-style': host.settings.get('badge-style'),
    'show-label': host.settings.get('show-label'),
    'icon-size': host.settings.get('icon-size'),
  });
}

export function svgSizeClass(size: IconGlyphSize): string {
  if (size === 'sm') return 'size-3 shrink-0';
  if (size === 'lg') return 'size-5 shrink-0';
  return 'size-4 shrink-0';
}

export function badgeVariantForStyle(
  style: IconBadgeStyle
): 'outline' | 'accent' | 'secondary' {
  if (style === 'filled') return 'accent';
  if (style === 'minimal') return 'secondary';
  return 'outline';
}
