// Client-side terminal stream store with profile fencing and explicit Take control / Stop.
// Adapted from deepseek-ai/deepseek-harness (packages/experimental/terminal-panel,
// commit da0d9842537f4ce472691d53ad9467eaa5a0b0a8, MIT, Copyright (c) 2026 DeepSeek).

import type { Host } from '@macro-inc/extension-sdk';

export type Controller = 'agent' | 'user';
export type TerminalState = 'running' | 'exited' | 'closed';

export interface TerminalTabRecord {
  readonly terminalId: string;
  readonly profileId: string;
  readonly name: string;
  readonly controller: Controller;
  readonly status: TerminalState;
  readonly lines: readonly string[];
}

export class TerminalStreamStore {
  private readonly tabs = new Map<string, TerminalTabRecord>();

  upsert(tab: TerminalTabRecord): void {
    this.tabs.set(tab.terminalId, tab);
  }

  /** Returns only tabs owned by `profileId`. Cross-profile tabs are invisible. */
  listForProfile(profileId: string): TerminalTabRecord[] {
    return [...this.tabs.values()].filter((tab) => tab.profileId === profileId);
  }

  /** Reads a terminal stream only if `profileId` owns it; otherwise returns null (not_found). */
  getForProfile(
    profileId: string,
    terminalId: string
  ): TerminalTabRecord | null {
    const tab = this.tabs.get(terminalId);
    if (!tab || tab.profileId !== profileId) return null;
    return tab;
  }

  takeOver(profileId: string, terminalId: string): TerminalTabRecord | null {
    const tab = this.getForProfile(profileId, terminalId);
    if (!tab || tab.status !== 'running') return null;
    const updated: TerminalTabRecord = { ...tab, controller: 'user' };
    this.tabs.set(terminalId, updated);
    return updated;
  }

  stop(profileId: string, terminalId: string): TerminalTabRecord | null {
    const tab = this.getForProfile(profileId, terminalId);
    if (!tab) return null;
    const updated: TerminalTabRecord = { ...tab, status: 'closed' };
    this.tabs.set(terminalId, updated);
    return updated;
  }

  clear(): void {
    this.tabs.clear();
  }

  size(): number {
    return this.tabs.size;
  }
}

export async function clearTerminalPreferences(host: Host): Promise<void> {
  const keys = await host.storage.list({ prefix: 'terminal-pref/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
}
