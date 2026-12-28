import '../../../src/index.css';
import { HomeBentoView } from '@app/features/home/bento/HomeBentoView';
import { HomeSurfaceProvider } from '@app/features/home/context/home-surface-context';
import { useHomeSurfaceTracker } from '@app/features/home/home-surface';
import { ConnectedMailAssistantWidget } from '@app/features/home/mail-assistant';
import { ConnectedSessionReviewWidget } from '@app/features/home/session-review';
import { MobileSettingsProvider } from '@app/features/settings/context/mobile-settings';
import { macroDarkTheme } from '@app/features/theme/themes/rox-dark';
import { macroLightTheme } from '@app/features/theme/themes/rox-light';
import { applyTheme } from '@app/features/theme/utils/themeUtils';
import { AnalyticsContextProvider } from '@app/lib/analytics/analytics-context';
import { PosthogProvider } from '@app/lib/analytics/posthog';
import { setInterfaceLanguage } from '@app/lib/i18n';
import { setGlobalSplitManager } from '@app/signal/splitLayout';
import type {
  SplitContent,
  SplitHandle,
  SplitManager,
} from '@components/app/split-layout/layoutManager';
import { ToastRegion } from '@core/component/Toast/ToastRegion';
import { EmailLinksContextProvider } from '@core/context/emailLinks';
import { UserContextProvider } from '@core/context/user';
import type { BlockOrchestrator } from '@core/orchestrator';
import { authKeys } from '@queries/auth/keys';
import { queryClient } from '@queries/client';
import { initializeGraphqlSoupCache } from '@service-storage/graphql-soup';
import { MemoryRouter, Route } from '@solidjs/router';
import { QueryClientProvider } from '@tanstack/solid-query';
import { createSignal } from 'solid-js';
import { render } from 'solid-js/web';
import { match } from 'ts-pattern';

// The person the spec's stubbed services answer for.
const VIEWER = 'macro|viewer@example.com';

const params = new URLSearchParams(window.location.search);

// What a widget opened, as the split layout would show it.
const [opened, setOpened] = createSignal<SplitContent>({
  type: 'component',
  id: 'home',
});
const split: Partial<SplitHandle> = { id: 'fixture', content: opened };
const manager: Partial<SplitManager> = {
  activeSplit: () => split as SplitHandle,
  splits: () => [split as SplitHandle],
  returnFocus: () => {},
  preloadContent: () => {},
  findOpenView: () => undefined,
  getOrchestrator: () => ({}) as BlockOrchestrator,
  openWithSplit: (next) => {
    setOpened(next);
    return { status: 'opened', split: split as SplitHandle };
  },
};
setGlobalSplitManager(manager as SplitManager);

queryClient.setQueryData(authKeys.userInfo.queryKey, {
  id: VIEWER,
  authenticated: true,
});

function HomeWidgetsFixture() {
  const tracker = useHomeSurfaceTracker();
  const [brief, setBrief] = createSignal(params.has('brief'));
  return (
    <HomeSurfaceProvider tracker={tracker}>
      <div class="h-dvh">
        <HomeBentoView
          renderWidget={(id) =>
            match(id)
              .with('mail-assistant', () => <ConnectedMailAssistantWidget />)
              .with('session-review', () => <ConnectedSessionReviewWidget />)
              .otherwise(() => null)
          }
          renderActivityDock={() => null}
          onShown={tracker.setShown}
          pages={
            <button type="button" onClick={() => setBrief(false)}>
              Widgets
            </button>
          }
          page={brief() ? () => <p>Brief</p> : undefined}
        />
        <output class="sr-only" data-testid="opened">
          {`${opened().type}:${opened().id}`}
        </output>
        <ToastRegion />
      </div>
    </HomeSurfaceProvider>
  );
}

function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <AnalyticsContextProvider>
        <PosthogProvider>
          <UserContextProvider>
            <EmailLinksContextProvider>
              <MobileSettingsProvider>
                <HomeWidgetsFixture />
              </MobileSettingsProvider>
            </EmailLinksContextProvider>
          </UserContextProvider>
        </PosthogProvider>
      </AnalyticsContextProvider>
    </QueryClientProvider>
  );
}

setInterfaceLanguage(params.get('lang') === 'en' ? 'en' : 'ru');
applyTheme(
  params.get('theme') === 'dark' ? macroDarkTheme.id : macroLightTheme.id
);

const root = document.getElementById('root');
if (!root) throw new Error('missing #root');
// The spec turns the browser cache off, so the lists are read from the network.
await initializeGraphqlSoupCache();
render(
  () => (
    <MemoryRouter>
      <Route path="*" component={App} />
    </MemoryRouter>
  ),
  root
);
