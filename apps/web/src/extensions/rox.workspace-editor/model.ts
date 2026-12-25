// Pure editor tab, search, and revision conflict state for rox.workspace-editor.
// Adapted from abdoutelb/bb-plugin-files-editor (commit
// aa5b5f8fe26ac6ed373ca1e8e3651d7ace210e39, MIT, Copyright (c) 2026 AbdElrahman Telb).

import type { Host } from '@rox-one/extension-sdk';

export const MAX_OPEN_TABS = 12;
export const MAX_EDIT_BYTES = 4 * 1024 * 1024;
export const MAX_SEARCH_HITS = 2000;
export const EDITOR_SESSION_KEY = 'editor-session';
export const WORKSPACE_TREE_KEY = 'workspace-tree';
export const WORKSPACE_FILE_KEY = 'workspace-file';

/** Matches roxd Contract 17.2 `FileEntryKind`. */
export type FileEntryKind = 'file' | 'directory' | 'symlink';

/** Matches roxd Contract 17.2 `FileEntryInfo`. */
export interface FileEntryInfo {
  readonly name: string;
  readonly kind: FileEntryKind;
  readonly size: number;
  readonly modifiedAtMs: number;
  readonly revision: string;
}

/** Matches roxd Contract 17.2 `FileSearchMatch`. */
export interface FileSearchMatch {
  readonly path: string;
  readonly line: number;
  readonly column: number;
  readonly text: string;
}

/** Matches roxd Contract 17.2 `FilesRequest`. */
export type FilesLeaseRequest =
  | { readonly op: 'list'; readonly path: string; readonly depth: number }
  | { readonly op: 'stat'; readonly path: string }
  | {
      readonly op: 'read';
      readonly path: string;
      readonly offset: number;
      readonly length: number;
    }
  | {
      readonly op: 'write';
      readonly path: string;
      readonly chunkBase64: string;
      readonly seq: number;
      readonly last: boolean;
      readonly ifRevision?: string;
    }
  | { readonly op: 'rename'; readonly from: string; readonly to: string }
  | { readonly op: 'makeDir'; readonly path: string }
  | {
      readonly op: 'search';
      readonly path: string;
      readonly query: string;
      readonly maxResults: number;
    };

/** Matches roxd Contract 17.2 `FilesResponse`. */
export type FilesLeaseResponse =
  | { readonly result: 'entries'; readonly entries: readonly FileEntryInfo[] }
  | { readonly result: 'stat'; readonly entry: FileEntryInfo }
  | {
      readonly result: 'chunk';
      readonly dataBase64: string;
      readonly seq: number;
      readonly last: boolean;
      readonly revision: string;
    }
  | { readonly result: 'written'; readonly revision: string }
  | { readonly result: 'done' }
  | {
      readonly result: 'matches';
      readonly matches: readonly FileSearchMatch[];
    };

export interface StoredWorkspaceFile {
  readonly path: string;
  readonly content: string;
  readonly sha256: string;
  readonly revision: string;
  readonly readOnly: boolean;
  readonly size: number;
  readonly modifiedAtMs: number;
}

export interface EditorTab {
  readonly path: string;
  readonly sha256: string;
  readonly savedContent: string;
  readonly draftContent: string;
  readonly readOnly: boolean;
  readonly scrollTop: number;
  readonly storageRevision?: number;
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
  | {
      readonly status: 'written';
      readonly sha256: string;
      readonly storageRevision?: number;
    }
  | {
      readonly status: 'conflict';
      readonly currentSha256: string;
      readonly currentContent: string;
    };

export interface WorkspaceSearchOutcome {
  readonly hits: readonly FileSearchMatch[];
  readonly truncated: boolean;
  readonly errorKey?: 'error_invalid_regex';
}

export function workspaceFileKey(sessionId: string, path: string): string {
  return `${WORKSPACE_FILE_KEY}/${sessionId}/${path}`;
}

export function workspaceTreeKey(sessionId: string): string {
  return `${WORKSPACE_TREE_KEY}/${sessionId}`;
}

export function fileExtension(path: string): string | null {
  const name = path.split('/').pop() ?? path;
  const idx = name.lastIndexOf('.');
  if (idx <= 0 || idx === name.length - 1) return null;
  return name.slice(idx + 1).toLowerCase();
}

export function isDirtyTab(tab: EditorTab): boolean {
  return tab.draftContent !== tab.savedContent;
}

export function shouldShowPath(
  path: string,
  excludedDirectories: readonly string[],
  showHidden: boolean
): boolean {
  const segments = path.split('/').filter((segment) => segment.length > 0);
  if (segments.length === 0) return false;
  for (let i = 0; i < segments.length; i += 1) {
    const seg = segments[i]!;
    if (!showHidden && seg.startsWith('.')) return false;
    if (i < segments.length - 1 && excludedDirectories.includes(seg)) {
      return false;
    }
    if (excludedDirectories.includes(seg)) return false;
  }
  return true;
}

export function filterWorkspacePaths(
  entries: readonly FileEntryInfo[],
  query: string
): FileEntryInfo[] {
  const needle = query.trim().toLowerCase();
  const files = entries.filter((entry) => entry.kind !== 'directory');
  if (needle.length === 0) return files;
  return files.filter((entry) => entry.name.toLowerCase().includes(needle));
}

function escapeRegexLiteral(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

export function searchWorkspaceFiles(
  files: readonly StoredWorkspaceFile[],
  query: string,
  isRegex: boolean,
  maxHits: number = MAX_SEARCH_HITS
): WorkspaceSearchOutcome {
  if (query.length === 0) {
    return { hits: [], truncated: false };
  }
  let matcher: RegExp;
  try {
    matcher = new RegExp(isRegex ? query : escapeRegexLiteral(query));
  } catch {
    return { hits: [], truncated: false, errorKey: 'error_invalid_regex' };
  }
  const hits: FileSearchMatch[] = [];
  let truncated = false;
  for (const file of files) {
    if (file.size > MAX_EDIT_BYTES) continue;
    const lines = file.content.split('\n');
    for (let i = 0; i < lines.length; i += 1) {
      const lineText = lines[i] ?? '';
      const match = matcher.exec(lineText);
      if (match) {
        hits.push({
          path: file.path,
          line: i + 1,
          column: match.index + 1,
          text: lineText.slice(0, 200),
        });
        if (hits.length >= maxHits) {
          truncated = true;
          break;
        }
      }
    }
    if (truncated) break;
  }
  return { hits, truncated };
}

export async function sha256Hex(text: string): Promise<string> {
  if (typeof crypto !== 'undefined' && crypto.subtle) {
    const encoded = new TextEncoder().encode(text);
    const digest = await crypto.subtle.digest('SHA-256', encoded);
    return Array.from(new Uint8Array(digest))
      .map((b) => b.toString(16).padStart(2, '0'))
      .join('');
  }
  let hash = 2166136261;
  for (let i = 0; i < text.length; i += 1) {
    hash ^= text.charCodeAt(i);
    hash = Math.imul(hash, 16777619);
  }
  return (hash >>> 0).toString(16).padStart(8, '0');
}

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

export function closeTab(
  tabs: readonly EditorTab[],
  activePath: string | null,
  path: string
): { readonly tabs: EditorTab[]; readonly activePath: string | null } {
  const nextTabs = tabs.filter((tab) => tab.path !== path);
  if (activePath !== path) {
    return { tabs: nextTabs, activePath };
  }
  return {
    tabs: nextTabs,
    activePath: nextTabs[nextTabs.length - 1]?.path ?? null,
  };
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
  conflict: RevisionConflict,
  storageRevision?: number
): EditorTab[] {
  return tabs.map((tab) =>
    tab.path === conflict.path
      ? {
          ...tab,
          sha256: conflict.currentSha256,
          savedContent: conflict.currentContent,
          draftContent: conflict.currentContent,
          storageRevision,
        }
      : tab
  );
}

export function applyWritten(
  tabs: readonly EditorTab[],
  path: string,
  newSha256: string,
  writtenContent: string,
  storageRevision?: number
): EditorTab[] {
  return tabs.map((tab) =>
    tab.path === path
      ? {
          ...tab,
          sha256: newSha256,
          savedContent: writtenContent,
          draftContent: writtenContent,
          storageRevision: storageRevision ?? tab.storageRevision,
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

export async function loadWorkspaceTree(
  host: Host,
  sessionId: string
): Promise<FileEntryInfo[]> {
  const entry = await host.storage.get<FileEntryInfo[]>(
    workspaceTreeKey(sessionId)
  );
  return Array.isArray(entry?.value) ? entry.value : [];
}

export async function loadWorkspaceFile(
  host: Host,
  sessionId: string,
  path: string
): Promise<{ file: StoredWorkspaceFile; storageRevision: number } | undefined> {
  const entry = await host.storage.get<StoredWorkspaceFile>(
    workspaceFileKey(sessionId, path)
  );
  if (!entry?.value) return undefined;
  return { file: entry.value, storageRevision: entry.revision };
}

export async function saveWorkspaceFileWithRevision(
  host: Host,
  sessionId: string,
  tab: EditorTab,
  content: string,
  forceOverwrite: boolean
): Promise<SaveResult> {
  const key = workspaceFileKey(sessionId, tab.path);
  const existing = await host.storage.get<StoredWorkspaceFile>(key);
  if (
    !forceOverwrite &&
    existing?.value &&
    existing.value.sha256 !== tab.sha256
  ) {
    return {
      status: 'conflict',
      currentSha256: existing.value.sha256,
      currentContent: existing.value.content,
    };
  }
  const nextSha = await sha256Hex(content);
  const nowMs = Date.now();
  const payload: StoredWorkspaceFile = {
    path: tab.path,
    content,
    sha256: nextSha,
    revision: `${nowMs * 1_000_000}-${content.length}`,
    readOnly: tab.readOnly || content.length > MAX_EDIT_BYTES,
    size: content.length,
    modifiedAtMs: nowMs,
  };
  const writeOptions =
    !forceOverwrite && existing !== undefined
      ? { ifRevision: existing.revision }
      : undefined;
  const saved = await host.storage.set(key, payload, writeOptions);
  return {
    status: 'written',
    sha256: nextSha,
    storageRevision: saved.revision,
  };
}

export async function deleteEditorData(host: Host): Promise<void> {
  const keys = await host.storage.list({ prefix: `${EDITOR_SESSION_KEY}/` });
  for (const key of keys) {
    await host.storage.delete(key);
  }
}
