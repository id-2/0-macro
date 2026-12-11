// Pure editor tab, search, and revision conflict state for rox.workspace-editor.
// Adapted from abdoutelb/bb-plugin-files-editor (commit
// aa5b5f8fe26ac6ed373ca1e8e3651d7ace210e39, MIT, Copyright (c) 2026 AbdElrahman Telb).

import type { Host } from '@macro-inc/extension-sdk';

export const MAX_OPEN_TABS = 12;
export const MAX_EDIT_BYTES = 4 * 1024 * 1024;
export const EDITOR_SESSION_KEY = 'editor-session';

export interface EditorTab {
  readonly path: string;
  readonly sha256: string;
  readonly savedContent: string;
  readonly draftContent: string;
  readonly readOnly: boolean;
  readonly scrollTop: number;
}

export interface PersistedEditorSession {
  readonly tabs: readonly {
    readonly path: string;
    readonly scrollTop: number;
  }[];
  readonly activePath: string | null;
}

export interface RevisionConflict {
  readonly path: string;
  readonly expectedSha256: string;
  readonly currentSha256: string;
  readonly currentContent: string;
}

export type SaveResult =
  | { readonly status: 'written'; readonly sha256: string }
  | {
      readonly status: 'conflict';
      readonly currentSha256: string;
      readonly currentContent: string;
    };

export function openTab(
  tabs: readonly EditorTab[],
  next: EditorTab
): EditorTab[] {
  const existingIdx = tabs.findIndex((t) => t.path === next.path);
  if (existingIdx >= 0) {
    const updated = [...tabs];
    updated[existingIdx] = next;
    return updated;
  }
  const combined = [...tabs, next];
  if (combined.length > MAX_OPEN_TABS) {
    return combined.slice(combined.length - MAX_OPEN_TABS);
  }
  return combined;
}

export function updateDraft(
  tabs: readonly EditorTab[],
  path: string,
  draftContent: string
): EditorTab[] {
  return tabs.map((tab) =>
    tab.path === path && !tab.readOnly ? { ...tab, draftContent } : tab
  );
}

export function applyReload(
  tabs: readonly EditorTab[],
  conflict: RevisionConflict
): EditorTab[] {
  return tabs.map((tab) =>
    tab.path === conflict.path
      ? {
          ...tab,
          sha256: conflict.currentSha256,
          savedContent: conflict.currentContent,
          draftContent: conflict.currentContent,
        }
      : tab
  );
}

export function applyWritten(
  tabs: readonly EditorTab[],
  path: string,
  newSha256: string,
  writtenContent: string
): EditorTab[] {
  return tabs.map((tab) =>
    tab.path === path
      ? {
          ...tab,
          sha256: newSha256,
          savedContent: writtenContent,
          draftContent: writtenContent,
        }
      : tab
  );
}

/** Strips unsaved draft contents before persisting tab metadata to package KV. */
export function toPersistedSession(
  tabs: readonly EditorTab[],
  activePath: string | null
): PersistedEditorSession {
  return {
    tabs: tabs
      .slice(0, MAX_OPEN_TABS)
      .map((tab) => ({ path: tab.path, scrollTop: tab.scrollTop })),
    activePath,
  };
}

export async function saveEditorSession(
  host: Host,
  sessionId: string,
  tabs: readonly EditorTab[],
  activePath: string | null
): Promise<void> {
  const persisted = toPersistedSession(tabs, activePath);
  await host.storage.set(`${EDITOR_SESSION_KEY}/${sessionId}`, persisted);
}

export async function loadEditorSession(
  host: Host,
  sessionId: string
): Promise<PersistedEditorSession | undefined> {
  const entry = await host.storage.get<PersistedEditorSession>(
    `${EDITOR_SESSION_KEY}/${sessionId}`
  );
  return entry?.value;
}

export async function deleteEditorData(host: Host): Promise<void> {
  const keys = await host.storage.list({ prefix: `${EDITOR_SESSION_KEY}/` });
  for (const key of keys) {
    await host.storage.delete(key);
  }
}
