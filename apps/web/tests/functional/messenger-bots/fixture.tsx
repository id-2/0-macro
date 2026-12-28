import '../../../src/index.css';
import '@fontsource-variable/inter';
import { ExternalView } from '@app/features/external-view/external-view';
import {
  ExternalBotRouteView,
  ExternalChatRouteView,
} from '@app/features/external-view/route-views';
import { macroDarkTheme } from '@app/features/theme/themes/rox-dark';
import { macroLightTheme } from '@app/features/theme/themes/rox-light';
import { applyTheme } from '@app/features/theme/utils/themeUtils';
import { AnalyticsContextProvider } from '@app/lib/analytics/analytics-context';
import { PosthogProvider } from '@app/lib/analytics/posthog';
import {
  createMemoryHistory,
  createMemoryPaneStore,
  SplitRouter,
} from '@app/lib/split-router';
import { createTestPolicy } from '@app/lib/split-router/tests/fixtures';
import {
  externalBotRoute,
  externalChatRoute,
  externalRoute,
} from '@app/routes/routes';
import {
  SplitPanelContext,
  type SplitPanelContextType,
} from '@components/app/split-layout/context';
import type { SplitHandle } from '@components/app/split-layout/layoutManager';
import { ToastRegion } from '@core/component/Toast/ToastRegion';
import { UserContextProvider } from '@core/context/user';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { queryClient } from '@queries/client';
import { Route, Router } from '@solidjs/router';
import { QueryClientProvider } from '@tanstack/solid-query';
import { createSignal, Suspense } from 'solid-js';
import { render } from 'solid-js/web';

const params = new URLSearchParams(location.search);
document.documentElement.dataset.touchDevice = String(isTouchDevice());
applyTheme(
  params.get('theme') === 'dark' ? macroDarkTheme.id : macroLightTheme.id
);

/** External over the real routes, client and queries, in one pane. */
function ExternalFixture() {
  const [displayName, setDisplayName] = createSignal('');
  const handle: Partial<SplitHandle> = {
    displayName,
    setDisplayName,
    isFirst: () => true,
  };
  const panel: Partial<SplitPanelContextType> = {
    handle: handle as SplitHandle,
    splitHotkeyScope: 'external',
    isPanelActive: () => true,
    panelRef: () => null,
    panelSize: { width: innerWidth, height: innerHeight },
  };
  return (
    <SplitPanelContext.Provider value={panel as SplitPanelContextType}>
      <div class="h-dvh">
        <SplitRouter.Router
          history={createMemoryHistory(params.get('path') ?? '/external')}
          paneStore={createMemoryPaneStore()}
          policy={createTestPolicy().policy}
          defaultRoute={() => ({
            matches: [{ id: 'view-external', params: {} }],
          })}
        >
          <SplitRouter.Route
            definition={externalRoute}
            component={ExternalView}
          >
            <SplitRouter.Route
              definition={externalChatRoute}
              component={ExternalChatRouteView}
            />
            <SplitRouter.Route
              definition={externalBotRoute}
              component={ExternalBotRouteView}
            />
          </SplitRouter.Route>
        </SplitRouter.Router>
      </div>
      <ToastRegion />
    </SplitPanelContext.Provider>
  );
}

render(
  () => (
    <AnalyticsContextProvider>
      <PosthogProvider>
        <QueryClientProvider client={queryClient}>
          <UserContextProvider>
            <Suspense>
              <Router>
                <Route path="*" component={ExternalFixture} />
              </Router>
            </Suspense>
          </UserContextProvider>
        </QueryClientProvider>
      </PosthogProvider>
    </AnalyticsContextProvider>
  ),
  document.getElementById('root')!
);
