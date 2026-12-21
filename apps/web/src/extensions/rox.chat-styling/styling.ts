// Settings normalization, token-slot validation, and reversible root styling applier
// for `rox.chat-styling` (B20).
// Settings validation pattern adapted from diip3sh/bb-plugin-beautiful-chat `settings.ts`
// (MIT, Copyright (c) 2026 Diip3sh).

import type { CssTokenName, Host, SettingValue } from '@rox-one/extension-sdk';

export const COMPOSER_STYLES = ['default', 'raised'] as const;
export const TOOL_ROW_STYLES = ['surface', 'outline', 'plain'] as const;
export const WORK_INDICATORS = ['rox', 'grid', 'dots'] as const;

export type ComposerStyle = (typeof COMPOSER_STYLES)[number];
export type ToolRowStyle = (typeof TOOL_ROW_STYLES)[number];
export type WorkIndicatorStyle = (typeof WORK_INDICATORS)[number];

export interface ChatStylingSettings {
  readonly userBubbles: boolean;
  readonly composer: ComposerStyle;
  readonly toolRows: ToolRowStyle;
  readonly compactWorkRows: boolean;
  readonly workIndicator: WorkIndicatorStyle;
  readonly labelShimmer: boolean;
  readonly codeChips: boolean;
}

export const DECLARED_CHAT_SLOTS = [
  'message-bg',
  'message-fg',
  'message-border',
  'composer-bg',
  'composer-focus-ring',
  'tool-row-bg',
  'tool-row-border',
  'inline-code-bg',
  'inline-code-border',
  'work-indicator-accent',
] as const;

export const CHAT_SURFACE_ALLOWED_TOKENS = [
  '--rox-chat-bg',
  '--rox-chat-message-bg',
  '--rox-chat-message-fg',
  '--rox-chat-message-border',
  '--rox-chat-composer-bg',
  '--rox-chat-composer-focus-ring',
  '--rox-chat-tool-row-bg',
  '--rox-chat-tool-row-border',
  '--rox-chat-tool-row-padding',
  '--rox-chat-tool-row-gap',
  '--rox-chat-inline-code-bg',
  '--rox-chat-inline-code-border',
  '--rox-chat-work-indicator-accent',
  '--rox-chat-work-indicator-opacity',
  '--rox-chat-work-shimmer-duration',
] as const satisfies readonly CssTokenName[];

export const DEFAULT_CHAT_STYLING_SETTINGS: Readonly<
  Record<string, SettingValue>
> = {
  'user-bubbles': true,
  composer: 'raised',
  'tool-rows': 'surface',
  'compact-work-rows': true,
  'work-indicator': 'grid',
  'label-shimmer': true,
  'code-chips': true,
};

export type ChatStyleSlot = (typeof DECLARED_CHAT_SLOTS)[number];

/** Only semantic Rox design tokens (`var(--rox-...)` or `transparent`) are permitted. */
const ALLOWED_TOKEN_RE = /^(?:var\(--rox-[a-z0-9-]+\)|transparent)$/;

export type StyleSlotMap = Partial<Record<ChatStyleSlot, string>>;

export class ChatStylingError extends Error {
  constructor(
    readonly code: 'VARIANT_INVALID',
    message: string
  ) {
    super(message);
    this.name = 'ChatStylingError';
  }
}

export function normalizeChatStylingSettings(
  raw: Record<string, unknown>,
  prefersReducedMotion = false
): ChatStylingSettings {
  const composer =
    COMPOSER_STYLES.find((v) => v === raw['composer']) ?? 'raised';
  const toolRows =
    TOOL_ROW_STYLES.find(
      (v) => v === raw['tool-rows'] || v === raw['toolRows']
    ) ?? 'surface';
  const rawIndicator =
    WORK_INDICATORS.find(
      (v) => v === raw['work-indicator'] || v === raw['workIndicator']
    ) ?? 'grid';
  const bool = (k1: string, k2: string, def: boolean): boolean => {
    const val = raw[k1] !== undefined ? raw[k1] : raw[k2];
    return typeof val === 'boolean' ? val : def;
  };
  return {
    userBubbles: bool('user-bubbles', 'userBubbles', true),
    composer,
    toolRows,
    compactWorkRows: bool('compact-work-rows', 'compactWorkRows', true),
    workIndicator: prefersReducedMotion ? 'rox' : rawIndicator,
    labelShimmer: prefersReducedMotion
      ? false
      : bool('label-shimmer', 'labelShimmer', true),
    codeChips: bool('code-chips', 'codeChips', true),
  };
}

/** Validates a slot -> token map. Rejects undeclared slots and any literal color/CSS value. */
export function validateSlotMap(
  candidate: Record<string, string>
): Readonly<Record<string, string>> {
  const allowed = new Set<string>(DECLARED_CHAT_SLOTS);
  const validated: Record<string, string> = {};
  for (const [slot, token] of Object.entries(candidate)) {
    if (!allowed.has(slot)) {
      throw new ChatStylingError(
        'VARIANT_INVALID',
        `Undeclared chat style slot: ${slot}`
      );
    }
    if (!ALLOWED_TOKEN_RE.test(token)) {
      throw new ChatStylingError(
        'VARIANT_INVALID',
        `Slot ${slot} must reference a Rox theme token, got: ${token}`
      );
    }
    validated[slot] = token;
  }
  return validated;
}

export function buildSlotMap(
  settings: ChatStylingSettings
): Readonly<Record<string, string>> {
  const map: Record<string, string> = {
    'message-bg': settings.userBubbles ? 'var(--rox-message)' : 'transparent',
    'message-fg': 'var(--rox-content-0)',
    'message-border': settings.userBubbles ? 'var(--rox-edge)' : 'transparent',
    'composer-bg':
      settings.composer === 'raised'
        ? 'var(--rox-surface-1)'
        : 'var(--rox-input)',
    'composer-focus-ring': 'var(--rox-input-focus)',
    'tool-row-bg':
      settings.toolRows === 'surface' ? 'var(--rox-surface-1)' : 'transparent',
    'tool-row-border':
      settings.toolRows === 'outline' ? 'var(--rox-edge)' : 'transparent',
    'inline-code-bg': settings.codeChips
      ? 'var(--rox-inline-code)'
      : 'transparent',
    'inline-code-border': settings.codeChips
      ? 'var(--rox-edge)'
      : 'transparent',
    'work-indicator-accent': 'var(--rox-accent)',
  };
  return validateSlotMap(map);
}

export function prefersReducedMotion(): boolean {
  if (
    typeof window === 'undefined' ||
    typeof window.matchMedia !== 'function'
  ) {
    return false;
  }
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

export function readChatStylingSettings(host: Host): ChatStylingSettings {
  return normalizeChatStylingSettings(
    {
      'user-bubbles': host.settings.get('user-bubbles'),
      composer: host.settings.get('composer'),
      'tool-rows': host.settings.get('tool-rows'),
      'compact-work-rows': host.settings.get('compact-work-rows'),
      'work-indicator': host.settings.get('work-indicator'),
      'label-shimmer': host.settings.get('label-shimmer'),
      'code-chips': host.settings.get('code-chips'),
    },
    prefersReducedMotion()
  );
}

/** Builds allowlisted `--rox-chat-*` CSS tokens for the `chat-surface` `styleSlot`. */
export function buildStyleSlotTokens(
  settings: ChatStylingSettings
): Partial<Record<CssTokenName, string>> {
  const slots = buildSlotMap(settings);
  return {
    '--rox-chat-bg': 'transparent',
    '--rox-chat-message-bg': slots['message-bg'],
    '--rox-chat-message-fg': slots['message-fg'],
    '--rox-chat-message-border': slots['message-border'],
    '--rox-chat-composer-bg': slots['composer-bg'],
    '--rox-chat-composer-focus-ring': slots['composer-focus-ring'],
    '--rox-chat-tool-row-bg': slots['tool-row-bg'],
    '--rox-chat-tool-row-border': slots['tool-row-border'],
    '--rox-chat-tool-row-padding': settings.compactWorkRows
      ? '0.25rem 0.5rem'
      : '0.5rem 0.75rem',
    '--rox-chat-tool-row-gap': settings.compactWorkRows ? '0.25rem' : '0.5rem',
    '--rox-chat-inline-code-bg': slots['inline-code-bg'],
    '--rox-chat-inline-code-border': slots['inline-code-border'],
    '--rox-chat-work-indicator-accent': slots['work-indicator-accent'],
    '--rox-chat-work-indicator-opacity':
      settings.workIndicator === 'dots' ? '0.85' : '1',
    '--rox-chat-work-shimmer-duration': settings.labelShimmer ? '1.6s' : '0s',
  };
}

const APPLIED_ATTRS = [
  'data-rox-chat-styling',
  'data-rox-user-bubbles',
  'data-rox-composer',
  'data-rox-tool-rows',
  'data-rox-compact-rows',
  'data-rox-work-indicator',
  'data-rox-label-shimmer',
  'data-rox-code-chips',
] as const;

export class ChatStylingController {
  private root: HTMLElement | null = null;
  private hadStyleAttr = false;
  private appliedCssVars: string[] = [];
  private active = false;

  isActive(): boolean {
    return this.active;
  }

  refresh(settings: ChatStylingSettings): void {
    if (!this.active || !this.root) return;
    this.apply(this.root, settings);
  }

  apply(
    root: HTMLElement,
    settings: ChatStylingSettings,
    customSlots?: Record<string, string>
  ): Readonly<Record<string, string>> {
    const slots = customSlots
      ? validateSlotMap(customSlots)
      : buildSlotMap(settings);
    if (this.root !== root) {
      this.hadStyleAttr = root.hasAttribute('style');
    }
    this.root = root;

    // Update only attributes and CSS custom properties on the chat root;
    // never remount child nodes so composer draft text, focus, and caret stay untouched.
    root.setAttribute('data-rox-chat-styling', 'active');
    root.setAttribute(
      'data-rox-user-bubbles',
      settings.userBubbles ? 'on' : 'off'
    );
    root.setAttribute('data-rox-composer', settings.composer);
    root.setAttribute('data-rox-tool-rows', settings.toolRows);
    root.setAttribute(
      'data-rox-compact-rows',
      settings.compactWorkRows ? 'on' : 'off'
    );
    root.setAttribute('data-rox-work-indicator', settings.workIndicator);
    root.setAttribute(
      'data-rox-label-shimmer',
      settings.labelShimmer ? 'on' : 'off'
    );
    root.setAttribute('data-rox-code-chips', settings.codeChips ? 'on' : 'off');

    this.appliedCssVars = [];
    for (const [slot, token] of Object.entries(slots)) {
      const prop = `--rox-chat-slot-${slot}`;
      root.style.setProperty(prop, token);
      this.appliedCssVars.push(prop);
    }
    this.active = true;
    return slots;
  }

  remove(): void {
    if (this.root) {
      for (const attr of APPLIED_ATTRS) {
        this.root.removeAttribute(attr);
      }
      for (const prop of this.appliedCssVars) {
        this.root.style.removeProperty(prop);
      }
      if (!this.hadStyleAttr && this.root.getAttribute('style') === '') {
        this.root.removeAttribute('style');
      }
    }
    this.appliedCssVars = [];
    this.root = null;
    this.hadStyleAttr = false;
    this.active = false;
  }
}
