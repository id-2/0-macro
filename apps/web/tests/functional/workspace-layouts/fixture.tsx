import '@fontsource-variable/inter';
import '../../../src/index.css';
import { openWorkspaceLayouts } from '@app/features/workspace-layouts/open-workspace-layouts';
import { createWorkspaceLayoutHost } from '@app/features/workspace-layouts/workspace-layout-host';
import {
  createMemoryHistory,
  createMemoryPaneStore,
  createSplitRouter,
  type Entry,
  type PaneId,
} from '@app/lib/split-router';
import {
  appRoutes,
  createTestPolicy,
} from '@app/lib/split-router/tests/fixtures';
import { setGlobalWorkspaceLayoutHost } from '@app/signal/tabLayout';
import { TiledSplits } from '@components/app/split-layout/TiledSplits';
import { NO_SPLITS_TAB_HOST } from '@components/app/tab-layout/DesktopTabsController';
import { createTabManager } from '@components/app/tab-layout/tab-manager';
import { fireAndForget } from '@core/util/fireAndForget';
import { queryClient } from '@queries/client';
import { QueryClientProvider } from '@tanstack/solid-query';
import { macroDarkTheme } from '@theme/themes/rox-dark';
import { macroLightTheme } from '@theme/themes/rox-light';
import { applyTheme } from '@theme/utils/themeUtils';
import { Button, ImperativeDialogHost } from '@ui';
import { For, onMount, Show, Suspense } from 'solid-js';
import { render } from 'solid-js/web';

const query = new URLSearchParams(window.location.search);

/** A window's tabs, splits and layouts over the real router, without app chrome. */
function Workspace() {
  const router = createSplitRouter({
    routes: appRoutes,
    history: createMemoryHistory(query.get('url') ?? '/home'),
    paneStore: createMemoryPaneStore<Entry>(),
    policy: createTestPolicy().policy,
  });
  const tabManager = query.has('tabs')
    ? createTabManager({
        router,
        manager: NO_SPLITS_TAB_HOST,
        userId: 'fixture-user',
      })
    : undefined;
  setGlobalWorkspaceLayoutHost(
    createWorkspaceLayoutHost({
      router,
      tabManager: () => tabManager,
      title: () => undefined,
    })
  );
  onMount(() =>
    applyTheme(query.has('dark') ? macroDarkTheme.id : macroLightTheme.id)
  );

  const layers = () => tabManager?.layerIds() ?? ['only'];
  const isLive = (layer: string) => tabManager?.isLive(layer) ?? true;
  const panesOf = (layer: string): readonly PaneId[] =>
    isLive(layer)
      ? router.panes()
      : ((tabManager?.layerSplits(layer) ??
          []) as readonly string[] as readonly PaneId[]);
  const routeOf = (pane: PaneId) =>
    router
      .entry(pane)
      ?.location.route.matches.map((match) => match.id)
      .at(-1);

  return (
    <div class="flex h-screen flex-col bg-canvas text-ink">
      <div class="flex gap-2 p-2">
        <Show when={tabManager}>
          {(manager) => (
            <>
              <For each={manager().tabs()}>
                {(tab, index) => (
                  <Button
                    variant="ghost"
                    aria-pressed={tab.id === manager().activeTabId()}
                    onClick={() => manager().activateTab(tab.id)}
                  >
                    Tab {index() + 1}
                  </Button>
                )}
              </For>
              <Button variant="ghost" onClick={() => manager().newTab()}>
                Add tab
              </Button>
            </>
          )}
        </Show>
        <Button
          onClick={() => fireAndForget(openWorkspaceLayouts(), 'fixture')}
        >
          Layouts
        </Button>
      </div>
      <div class="relative min-h-0 flex-1">
        <For each={layers()}>
          {(layer) => (
            <div
              class="absolute inset-0"
              classList={{ invisible: !isLive(layer) }}
              inert={!isLive(layer)}
            >
              <TiledSplits
                layout={() => {
                  const [first] = panesOf(layer);
                  return first && router.layoutOf(first);
                }}
                panes={() => panesOf(layer)}
                gutter={6}
                showDividers={false}
                onResize={router.resizeLayout}
                onArea={() => {}}
              >
                {(pane) => (
                  <section
                    data-route={routeOf(pane)}
                    class="markdown-content size-full overflow-y-auto rounded-lg bg-surface p-4"
                  >
                    <For each={Array.from({ length: 80 }, (_, line) => line)}>
                      {(line) => (
                        <p>
                          {routeOf(pane)} line {line}
                        </p>
                      )}
                    </For>
                  </section>
                )}
              </TiledSplits>
            </div>
          )}
        </For>
      </div>
    </div>
  );
}

render(
  () => (
    <QueryClientProvider client={queryClient}>
      <Suspense fallback={null}>
        <Workspace />
      </Suspense>
      <ImperativeDialogHost />
    </QueryClientProvider>
  ),
  document.getElementById('root')!
);
