/**
 * Reversible CSS-token chat & theme style slot manager (v0.2, B07 / B20).
 *
 * Security & reversibility invariants:
 * - Only allowlisted CSS custom properties matching `^--rox-(chat|ext)-[a-z0-9-]{1,48}$`
 *   AND declared in the contribution's `allowedTokens` may be written.
 * - Unsafe CSS values (`url(...)`, `expression(...)`, `@import`, `javascript:`, `;`, `{`, `}`,
 *   `<`, `>`, `\`, control chars, or length > 128) are rejected.
 * - Prior inline values are snapshotted per token before applying; disposing the registration
 *   reverts every modified token to its exact prior state (or removes it if previously unset),
 *   so disabling a package leaves zero styling residue in the DOM.
 */

export const CSS_TOKEN_NAME_PATTERN = /^--rox-(chat|ext)-[a-z0-9-]{1,48}$/;
export const THEME_TOKEN_NAME_PATTERN = /^--rox-[a-z0-9-]{1,64}$/;

export type ThemeAppearance = 'light' | 'dark';

export interface ThemeRegistration {
  readonly key: string;
  readonly packageId: string;
  readonly id: string;
  readonly labelKey: string;
  readonly appearance: ThemeAppearance;
  readonly tokens: Readonly<Record<string, string>>;
}

export function isValidThemeTokenName(name: string): boolean {
  return THEME_TOKEN_NAME_PATTERN.test(name);
}

/**
 * Reversible token applier for `theme` contributions (ready for W0-E's theme
 * service). Accepts any validated `--rox-*` token name with a safe CSS value.
 */
export function createThemeSlotManager(surface: StyleTargetSurface) {
  const active = new Map<string, Map<string, string>>();

  const revert = (key: string) => {
    const snapshots = active.get(key);
    if (!snapshots) return;
    active.delete(key);
    for (const [token, previous] of snapshots) {
      if (previous === '') {
        surface.removeProperty(token);
      } else {
        surface.setProperty(token, previous);
      }
    }
  };

  return {
    apply(theme: ThemeRegistration): AppliedStyleSlot {
      if (active.has(theme.key)) revert(theme.key);
      const snapshots = new Map<string, string>();
      const appliedTokens: string[] = [];

      for (const [name, value] of Object.entries(theme.tokens)) {
        if (!isValidThemeTokenName(name)) {
          throw new Error(`Disallowed theme token name: ${name}`);
        }
        if (!isSafeCssTokenValue(value)) {
          throw new Error(`Unsafe theme token value for ${name}`);
        }
      }

      for (const [name, value] of Object.entries(theme.tokens)) {
        snapshots.set(name, surface.getPropertyValue(name));
        surface.setProperty(name, value.trim());
        appliedTokens.push(name);
      }

      active.set(theme.key, snapshots);
      let disposed = false;
      return {
        key: theme.key,
        slot: 'theme',
        appliedTokens,
        dispose: () => {
          if (disposed) return;
          disposed = true;
          revert(theme.key);
        },
      };
    },
    activeKeys: () => [...active.keys()],
    disposeAll: () => {
      for (const key of [...active.keys()]) revert(key);
    },
  };
}

export interface StyleTargetSurface {
  getPropertyValue(name: string): string;
  setProperty(name: string, value: string): void;
  removeProperty(name: string): void;
}

export function isValidCssTokenName(name: string): boolean {
  return CSS_TOKEN_NAME_PATTERN.test(name);
}

export function isSafeCssTokenValue(value: string): boolean {
  const trimmed = value.trim();
  if (trimmed.length === 0 || trimmed.length > 128) return false;
  for (let i = 0; i < trimmed.length; i++) {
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

export interface AppliedStyleSlot {
  readonly key: string;
  readonly slot: string;
  readonly appliedTokens: readonly string[];
  /** Reverts every CSS token touched by this registration back to its prior value. */
  dispose(): void;
}

export interface StyleSlotManager {
  apply(options: {
    key: string;
    slot: string;
    allowedTokens: readonly string[];
    tokens: Readonly<Record<string, string | undefined>>;
  }): AppliedStyleSlot;
  activeKeys(): readonly string[];
  disposeAll(): void;
}

export function createStyleSlotManager(
  surface: StyleTargetSurface
): StyleSlotManager {
  const active = new Map<
    string,
    {
      slot: string;
      snapshots: Map<string, string>;
    }
  >();

  const revert = (key: string) => {
    const entry = active.get(key);
    if (!entry) return;
    active.delete(key);
    for (const [token, previous] of entry.snapshots) {
      if (previous === '') {
        surface.removeProperty(token);
      } else {
        surface.setProperty(token, previous);
      }
    }
  };

  return {
    apply({ key, slot, allowedTokens, tokens }) {
      if (active.has(key)) revert(key);
      const allowSet = new Set(allowedTokens.filter(isValidCssTokenName));
      const snapshots = new Map<string, string>();
      const appliedTokens: string[] = [];

      for (const [name, value] of Object.entries(tokens)) {
        if (value === undefined) continue;
        if (!allowSet.has(name) || !isValidCssTokenName(name)) {
          throw new Error(`Disallowed CSS token name: ${name}`);
        }
        if (!isSafeCssTokenValue(value)) {
          throw new Error(`Unsafe CSS token value for ${name}`);
        }
      }

      for (const [name, value] of Object.entries(tokens)) {
        if (value === undefined) continue;
        snapshots.set(name, surface.getPropertyValue(name));
        surface.setProperty(name, value.trim());
        appliedTokens.push(name);
      }

      active.set(key, { slot, snapshots });
      let disposed = false;
      return {
        key,
        slot,
        appliedTokens,
        dispose: () => {
          if (disposed) return;
          disposed = true;
          revert(key);
        },
      };
    },
    activeKeys: () => [...active.keys()],
    disposeAll: () => {
      for (const key of [...active.keys()]) revert(key);
    },
  };
}
