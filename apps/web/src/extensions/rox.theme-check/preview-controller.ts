// Owner-scoped reversible theme preview controller.
// Never mutates persisted theme settings (`macro-selected-theme`, `html-color-theme`,
// or `currentThemeId`); always restores the exact pre-preview live token snapshot
// on close or extension disable.

import { isThemeV3 } from './contrast';

export interface ThemeEnvironment {
  currentThemeId: string;
  liveMode: 'light' | 'dark';
  liveTokens: Record<string, string>;
  persisted: Record<string, string>;
}

export interface PreviewSnapshot {
  readonly ownerId: string;
  readonly themeId: string;
  readonly prevMode: 'light' | 'dark';
  readonly prevTokens: Record<string, string>;
}

export class ThemePreviewError extends Error {
  constructor(
    readonly code: 'theme_invalid' | 'owner_conflict',
    message: string
  ) {
    super(message);
    this.name = 'ThemePreviewError';
  }
}

export class PreviewController {
  private active: PreviewSnapshot | null = null;
  private boundEnv: ThemeEnvironment | null = null;

  isActive(): boolean {
    return this.active !== null;
  }

  activeOwner(): string | null {
    return this.active?.ownerId ?? null;
  }

  beginPreview(
    ownerId: string,
    candidate: unknown,
    env: ThemeEnvironment
  ): PreviewSnapshot {
    if (!isThemeV3(candidate)) {
      throw new ThemePreviewError(
        'theme_invalid',
        'Theme failed ThemeV3 validation'
      );
    }
    if (this.active && this.active.ownerId !== ownerId) {
      throw new ThemePreviewError(
        'owner_conflict',
        `Preview already owned by ${this.active.ownerId}`
      );
    }
    const baseSnapshot: PreviewSnapshot = this.active ?? {
      ownerId,
      themeId: candidate.id,
      prevMode: env.liveMode,
      prevTokens: { ...env.liveTokens },
    };
    this.active = { ...baseSnapshot, themeId: candidate.id };
    this.boundEnv = env;

    // Apply only to live tokens and live mode; never touch env.currentThemeId or env.persisted.
    env.liveMode = candidate.mode;
    env.liveTokens = { ...baseSnapshot.prevTokens, ...candidate.tokens };
    return this.active;
  }

  endPreview(ownerId: string): boolean {
    if (!this.active) return false;
    if (this.active.ownerId !== ownerId) {
      throw new ThemePreviewError(
        'owner_conflict',
        `Cannot end preview owned by ${this.active.ownerId}`
      );
    }
    this.restore();
    return true;
  }

  forceRestore(): boolean {
    if (!this.active) return false;
    this.restore();
    return true;
  }

  private restore(): void {
    if (this.active && this.boundEnv) {
      this.boundEnv.liveMode = this.active.prevMode;
      this.boundEnv.liveTokens = { ...this.active.prevTokens };
    }
    this.active = null;
    this.boundEnv = null;
  }
}
