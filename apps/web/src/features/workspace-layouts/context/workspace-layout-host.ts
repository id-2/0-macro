import type { WorkspaceLayoutState } from '../core/workspace-layout';

/** The window whose tabs and panes a layout saves and opens. */
export type WorkspaceLayoutHost = {
  /** False where the window shows one tab of a layout: its active one. */
  hasTabs: () => boolean;
  capture: () => WorkspaceLayoutState;
  /** False when an open pane refused to close, such as over unsaved changes. */
  restore: (state: WorkspaceLayoutState) => Promise<boolean>;
};
