import type { WorkspaceLayoutHost } from '@app/features/workspace-layouts/context/workspace-layout-host';
import type { TabManager } from '@components/app/tab-layout/tab-manager';
import { createSignal } from 'solid-js';

/**
 * The desktop tab manager, set while tabs are enabled (macOS desktop app).
 * Published globally like `globalSplitManager`, because the title bar, global
 * hotkeys, and the router middleware live outside the owning provider.
 */
export const [globalTabManager, setGlobalTabManager] =
  createSignal<TabManager>();

/**
 * The window's layout, for saving under a name and opening again; set while a
 * split layout is mounted. The rail and global commands live outside it.
 */
export const [globalWorkspaceLayoutHost, setGlobalWorkspaceLayoutHost] =
  createSignal<WorkspaceLayoutHost>();
