import type { SplitRouter } from '@app/lib/split-router';
import type { TabManager } from '@components/app/tab-layout/tab-manager';
import type { WorkspaceLayoutHost } from './context/workspace-layout-host';
import {
  activeTabOf,
  savedTitle,
  type WorkspaceLayoutTab,
} from './core/workspace-layout';

type Portable = ReturnType<TabManager['portableTabs']>['tabs'][number];

const toLayoutTab = ({
  title,
  paneCount,
  layout,
}: Portable): WorkspaceLayoutTab => ({
  title: savedTitle(title),
  paneCount,
  url: layout.href,
  sizes: layout.sizes.map((shares) => [...shares]),
});

/** Saves and opens the tabs of `tabManager`, or the router's panes without one. */
export function createWorkspaceLayoutHost(options: {
  router: SplitRouter;
  tabManager: () => TabManager | undefined;
  title: () => string | undefined;
}): WorkspaceLayoutHost {
  const { router, tabManager, title } = options;

  return {
    hasTabs: () => tabManager() !== undefined,

    capture() {
      const saved = tabManager()?.portableTabs();
      if (saved) {
        return { activeTab: saved.active, tabs: saved.tabs.map(toLayoutTab) };
      }

      const tab = toLayoutTab({
        title: title(),
        paneCount: router.panes().length,
        layout: router.portableLayout(router.layoutSnapshot()),
      });
      return { activeTab: 0, tabs: [tab] };
    },

    async restore(state) {
      const tabs = tabManager();
      if (tabs) {
        return tabs.replaceTabs({
          active: state.activeTab,
          tabs: state.tabs.map((tab) => ({
            title: tab.title ?? undefined,
            paneCount: tab.paneCount,
            layout: { href: tab.url, sizes: tab.sizes },
          })),
        });
      }

      const tab = activeTabOf(state);
      if (!tab) return false;
      const result = await router.restoreLayout(
        router.layoutFromHref(tab.url, tab.sizes)
      );
      return result.status !== 'cancelled';
    },
  };
}
