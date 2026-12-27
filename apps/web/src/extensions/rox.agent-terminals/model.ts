// Client-side terminal stream store with profile fencing, bounded scrollback,
// and explicit Take control / Resize / Signal / Stop.
// Adapted from deepseek-ai/deepseek-harness (packages/experimental/terminal-panel,
// commit da0d9842537f4ce472691d53ad9467eaa5a0b0a8, MIT, Copyright (c) 2026 DeepSeek).

import type { Host } from '@rox-one/extension-sdk';

export const DEFAULT_MAX_SCROLLBACK_BYTES = 65_536;

export type Controller = 'agent' | 'user';
export type TerminalState = 'running' | 'exited' | 'closed';

/** Matches roxd Contract 17.3 `TerminalSignalKind`. */
export type TerminalSignalKind = 'interrupt' | 'terminate' | 'kill';

/** Matches roxd Contract 17.3 `TerminalRequest`. */
export type TerminalPtyRequest =
  | {
      readonly op: 'spawn';
      readonly profileId: string;
      readonly cwd: string;
      readonly cols: number;
      readonly rows: number;
    }
  | { readonly op: 'attach'; readonly profileId: string }
  | {
      readonly op: 'input';
      readonly profileId: string;
      readonly seq: number;
      readonly dataBase64: string;
    }
  | {
      readonly op: 'resize';
      readonly profileId: string;
      readonly cols: number;
      readonly rows: number;
    }
  | {
      readonly op: 'signal';
      readonly profileId: string;
      readonly signal: TerminalSignalKind;
    }
  | { readonly op: 'stop'; readonly profileId: string };

/** Matches roxd Contract 17.3 `TerminalResponse`. */
export type TerminalPtyResponse =
  | {
      readonly result: 'spawned';
      readonly terminalId: string;
      readonly pid: number;
      readonly shell: string;
    }
  | {
      readonly result: 'attached';
      readonly terminalId: string;
      readonly backlogBase64: string;
      readonly alive: boolean;
    }
  | { readonly result: 'ack' };

/** Matches roxd Contract 17.3 terminal events. */
export type TerminalPtyEvent =
  | { readonly event: 'terminalOutput'; readonly data: { dataBase64: string } }
  | {
      readonly event: 'terminalExited';
      readonly data: { exitCode?: number; signal?: string };
    };

export const TERMINAL_SIZE_PRESETS = [
  '80x24',
  '120x36',
  '160x40',
  '200x50',
] as const;

export type TerminalSizePreset = (typeof TERMINAL_SIZE_PRESETS)[number];

export function parseTerminalSizePreset(preset: string): {
  readonly cols: number;
  readonly rows: number;
} {
  const parts = preset.split('x');
  const cols = Number(parts[0]);
  const rows = Number(parts[1]);
  if (
    !Number.isInteger(cols) ||
    !Number.isInteger(rows) ||
    cols <= 0 ||
    rows <= 0
  ) {
    return { cols: 160, rows: 40 };
  }
  return { cols, rows };
}

export function measureLinesBytes(lines: readonly string[]): number {
  let total = 0;
  for (const line of lines) {
    total += line.length + 1;
  }
  return total;
}

export function appendBoundedLines(
  existing: readonly string[],
  incoming: readonly string[],
  maxBytes: number = DEFAULT_MAX_SCROLLBACK_BYTES
): { readonly lines: string[]; readonly bytes: number } {
  const next = [...existing, ...incoming];
  let bytes = measureLinesBytes(next);
  while (bytes > maxBytes && next.length > 0) {
    const evicted = next.shift();
    if (evicted !== undefined) {
      bytes = Math.max(0, bytes - (evicted.length + 1));
    }
  }
  return { lines: next, bytes };
}

export interface TerminalTabRecord {
  readonly terminalId: string;
  readonly profileId: string;
  readonly name: string;
  readonly controller: Controller;
  readonly status: TerminalState;
  readonly lines: readonly string[];
  readonly sessionId?: string;
  readonly pid?: number;
  readonly shell?: string;
  readonly cols?: number;
  readonly rows?: number;
  readonly nextSeq?: number;
  readonly scrollbackBytes?: number;
  readonly maxScrollbackBytes?: number;
  readonly alive?: boolean;
}

type StoreListener = () => void;

export class TerminalStreamStore {
  private readonly tabs = new Map<string, TerminalTabRecord>();
  private readonly listeners = new Set<StoreListener>();
  private revision = 0;

  private notify(): void {
    this.revision += 1;
    for (const listener of this.listeners) {
      listener();
    }
  }

  getRevision(): number {
    return this.revision;
  }

  subscribe(listener: StoreListener): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  upsert(tab: TerminalTabRecord): void {
    const maxBytes = tab.maxScrollbackBytes ?? DEFAULT_MAX_SCROLLBACK_BYTES;
    const bounded = appendBoundedLines([], tab.lines, maxBytes);
    this.tabs.set(tab.terminalId, {
      ...tab,
      lines: bounded.lines,
      scrollbackBytes: bounded.bytes,
      maxScrollbackBytes: maxBytes,
      alive: tab.alive ?? tab.status === 'running',
    });
    this.notify();
  }

  /** Returns only tabs owned by `profileId`. Cross-profile tabs are invisible. */
  listForProfile(profileId: string, sessionId?: string): TerminalTabRecord[] {
    return [...this.tabs.values()].filter((tab) => {
      if (tab.profileId !== profileId) return false;
      if (sessionId && tab.sessionId && tab.sessionId !== sessionId) {
        return false;
      }
      return true;
    });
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

  appendOutput(
    profileId: string,
    terminalId: string,
    lines: readonly string[],
    maxBytes?: number
  ): TerminalTabRecord | null {
    const tab = this.getForProfile(profileId, terminalId);
    if (!tab) return null;
    const limit =
      maxBytes ?? tab.maxScrollbackBytes ?? DEFAULT_MAX_SCROLLBACK_BYTES;
    const bounded = appendBoundedLines(tab.lines, lines, limit);
    const updated: TerminalTabRecord = {
      ...tab,
      lines: bounded.lines,
      scrollbackBytes: bounded.bytes,
      maxScrollbackBytes: limit,
      nextSeq: (tab.nextSeq ?? 0) + lines.length,
    };
    this.tabs.set(terminalId, updated);
    this.notify();
    return updated;
  }

  clearOutput(profileId: string, terminalId: string): TerminalTabRecord | null {
    const tab = this.getForProfile(profileId, terminalId);
    if (!tab) return null;
    const updated: TerminalTabRecord = {
      ...tab,
      lines: [],
      scrollbackBytes: 0,
    };
    this.tabs.set(terminalId, updated);
    this.notify();
    return updated;
  }

  takeOver(profileId: string, terminalId: string): TerminalTabRecord | null {
    const tab = this.getForProfile(profileId, terminalId);
    if (!tab || tab.status !== 'running') return null;
    const updated: TerminalTabRecord = { ...tab, controller: 'user' };
    this.tabs.set(terminalId, updated);
    this.notify();
    return updated;
  }

  sendInput(
    profileId: string,
    terminalId: string,
    text: string
  ): TerminalTabRecord | null {
    const tab = this.getForProfile(profileId, terminalId);
    if (!tab || tab.status !== 'running') return null;
    const maxBytes = tab.maxScrollbackBytes ?? DEFAULT_MAX_SCROLLBACK_BYTES;
    const bounded = appendBoundedLines(tab.lines, [`$ ${text}`], maxBytes);
    const updated: TerminalTabRecord = {
      ...tab,
      controller: 'user',
      lines: bounded.lines,
      scrollbackBytes: bounded.bytes,
      nextSeq: (tab.nextSeq ?? 0) + 1,
    };
    this.tabs.set(terminalId, updated);
    this.notify();
    return updated;
  }

  resize(
    profileId: string,
    terminalId: string,
    cols: number,
    rows: number
  ): TerminalTabRecord | null {
    if (cols <= 0 || rows <= 0) return null;
    const tab = this.getForProfile(profileId, terminalId);
    if (!tab || tab.status !== 'running') return null;
    const updated: TerminalTabRecord = { ...tab, cols, rows };
    this.tabs.set(terminalId, updated);
    this.notify();
    return updated;
  }

  signal(
    profileId: string,
    terminalId: string,
    signal: TerminalSignalKind
  ): TerminalTabRecord | null {
    const tab = this.getForProfile(profileId, terminalId);
    if (!tab || tab.status !== 'running') return null;
    const terminates = signal === 'terminate' || signal === 'kill';
    const label =
      signal === 'interrupt'
        ? 'SIGINT'
        : signal === 'terminate'
          ? 'SIGTERM'
          : 'SIGKILL';
    const maxBytes = tab.maxScrollbackBytes ?? DEFAULT_MAX_SCROLLBACK_BYTES;
    const bounded = appendBoundedLines(
      tab.lines,
      [`[signal] ${label}`],
      maxBytes
    );
    const updated: TerminalTabRecord = {
      ...tab,
      lines: bounded.lines,
      scrollbackBytes: bounded.bytes,
      status: terminates ? 'closed' : tab.status,
      alive: !terminates,
    };
    this.tabs.set(terminalId, updated);
    this.notify();
    return updated;
  }

  stop(profileId: string, terminalId: string): TerminalTabRecord | null {
    const tab = this.getForProfile(profileId, terminalId);
    if (!tab) return null;
    const updated: TerminalTabRecord = {
      ...tab,
      status: 'closed',
      alive: false,
    };
    this.tabs.set(terminalId, updated);
    this.notify();
    return updated;
  }

  clear(): void {
    this.tabs.clear();
    this.notify();
  }

  size(): number {
    return this.tabs.size;
  }
}

export const sharedTerminalStore = new TerminalStreamStore();

export async function clearTerminalPreferences(host: Host): Promise<void> {
  const keys = await host.storage.list({ prefix: 'terminal-pref/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
}
