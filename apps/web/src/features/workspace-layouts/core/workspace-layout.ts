/** One tab of a layout. The JSON shape the server stores. */
export type WorkspaceLayoutTab = {
  title?: string | null;
  /** A path inside the app that names every pane and how they tile. */
  url: string;
  paneCount: number;
  /** Each split's shares, depth-first from the root; the URL has none. */
  sizes: number[][];
};

export type WorkspaceLayoutState = {
  activeTab: number;
  tabs: WorkspaceLayoutTab[];
};

export type WorkspaceLayout = {
  id: string;
  name: string;
  state: WorkspaceLayoutState;
};

/** The most characters the server accepts in a layout's name. */
export const MAX_LAYOUT_NAME_LENGTH = 100;

/** The most characters the server accepts in a tab's title. */
const MAX_TAB_TITLE_LENGTH = 500;

/** `title` cut to what the server accepts, without splitting a character. */
export const savedTitle = (title: string | undefined): string | undefined =>
  title && [...title].slice(0, MAX_TAB_TITLE_LENGTH).join('');

export const activeTabOf = (
  state: WorkspaceLayoutState
): WorkspaceLayoutTab | undefined =>
  state.tabs[state.activeTab] ?? state.tabs[0];

export const paneTotal = (state: WorkspaceLayoutState): number =>
  state.tabs.reduce((total, tab) => total + tab.paneCount, 0);

/**
 * What saving `current` over `saved` stores. A window without tabs showed only
 * the active tab of `saved`, so it replaces that one and keeps the others.
 */
export function stateSavedOver(
  saved: WorkspaceLayoutState,
  current: WorkspaceLayoutState,
  hasTabs: boolean
): WorkspaceLayoutState {
  const tab = activeTabOf(current);
  if (hasTabs || !tab || saved.tabs.length < 2) return current;

  return { ...saved, tabs: saved.tabs.with(saved.activeTab, tab) };
}

/** Whether `name` is free among `layouts`, compared as the server does. */
export function isNameTaken(
  layouts: readonly WorkspaceLayout[],
  name: string,
  except?: string
): boolean {
  const wanted = name.trim().toLowerCase();

  return layouts.some(
    (layout) => layout.id !== except && layout.name.toLowerCase() === wanted
  );
}
