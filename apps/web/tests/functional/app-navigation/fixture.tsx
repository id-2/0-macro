import '../../../src/index.css';
import { MobileSettingsProvider } from '@app/features/settings/context/mobile-settings';
import { macroDarkTheme } from '@app/features/theme/themes/rox-dark';
import { macroLightTheme } from '@app/features/theme/themes/rox-light';
import { applyTheme } from '@app/features/theme/utils/themeUtils';
import { AnalyticsContextProvider } from '@app/lib/analytics/analytics-context';
import { PosthogProvider } from '@app/lib/analytics/posthog';
import { type InterfaceLanguage, setInterfaceLanguage } from '@app/lib/i18n';
import {
  createMemoryHistory,
  createMemoryPaneStore,
  createSplitRouter,
  defineRoute,
  SplitRouter,
} from '@app/lib/split-router';
import { createTestPolicy } from '@app/lib/split-router/tests/fixtures';
import { setGlobalSplitManager } from '@app/signal/splitLayout';
import { SIDEBAR_NEXT_NAV_ITEMS } from '@components/app/sidebar-next/nav-items';
import { NavigationLayout } from '@components/app/sidebar-next/navigation-layout';
import {
  type SidebarDensity,
  SidebarPrefsProvider,
  useSidebarPrefs,
} from '@components/app/sidebar-next/use-sidebar-prefs';
import type {
  SplitContent,
  SplitHandle,
  SplitManager,
} from '@components/app/split-layout/layoutManager';
import { ChannelDirectoryProvider } from '@core/context/channels';
import { UserContextProvider } from '@core/context/user';
import { staticChannelDirectory } from '@queries/channel/directory';
import { queryClient } from '@queries/client';
import { MemoryRouter, Route } from '@solidjs/router';
import { QueryClientProvider } from '@tanstack/solid-query';
import { createSignal, type ParentProps } from 'solid-js';
import { render } from 'solid-js/web';

const params = new URLSearchParams(window.location.search);
const top = params.get('position') === 'top';
const topBar = params.has('broken')
  ? () => {
      throw new Error('The top bar is broken');
    }
  : undefined;

const [content, setContent] = createSignal<SplitContent>({
  type: 'component',
  id: 'home',
});
const split: Partial<SplitHandle> = { id: 'fixture', content };
const manager: Partial<SplitManager> = {
  activeSplit: () => split as SplitHandle,
  splits: () => [split as SplitHandle],
  returnFocus: () => {},
  preloadContent: () => {},
  openWithSplit: (next) => {
    setContent(next);
    return { status: 'opened', split: split as SplitHandle };
  },
};
setGlobalSplitManager(manager as SplitManager);

/** Every destination on the navigation, in the density under test. */
function Preferences(props: ParentProps) {
  const { setSidebarDensity, setSidebarItemVisible } = useSidebarPrefs();
  setSidebarDensity((params.get('density') ?? 'C') as SidebarDensity);
  for (const item of SIDEBAR_NEXT_NAV_ITEMS)
    setSidebarItemVisible(item.id, true);
  return props.children;
}

function NavigationFixture() {
  const router = createSplitRouter({
    routes: {
      definitions: [defineRoute({ id: 'home', path: 'home' })],
      defaultRoute: () => ({ matches: [{ id: 'home', params: {} }] }),
    },
    history: createMemoryHistory('/home'),
    paneStore: createMemoryPaneStore(),
    policy: createTestPolicy().policy,
  });
  return (
    <SplitRouter.Root router={router}>
      <div class="flex h-dvh flex-col">
        <NavigationLayout visible top={top} topBar={topBar}>
          <main class="min-w-0 flex-1 p-2">
            <div class="size-full rounded-xl border border-edge-muted bg-panel" />
          </main>
        </NavigationLayout>
      </div>
      <output class="sr-only">{content().id}</output>
    </SplitRouter.Root>
  );
}

setInterfaceLanguage((params.get('lang') ?? 'ru') as InterfaceLanguage);
applyTheme(
  params.get('theme') === 'dark' ? macroDarkTheme.id : macroLightTheme.id
);

function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <AnalyticsContextProvider>
        <PosthogProvider>
          <UserContextProvider>
            <SidebarPrefsProvider>
              <Preferences>
                <MobileSettingsProvider>
                  <ChannelDirectoryProvider
                    directory={staticChannelDirectory(() => [])}
                  >
                    <NavigationFixture />
                  </ChannelDirectoryProvider>
                </MobileSettingsProvider>
              </Preferences>
            </SidebarPrefsProvider>
          </UserContextProvider>
        </PosthogProvider>
      </AnalyticsContextProvider>
    </QueryClientProvider>
  );
}

render(
  () => (
    <MemoryRouter>
      <Route path="*" component={App} />
    </MemoryRouter>
  ),
  document.getElementById('root')!
);
