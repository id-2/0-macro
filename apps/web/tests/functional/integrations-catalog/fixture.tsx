import '../../../src/index.css';
import { SettingsSearchTarget } from '@app/features/settings/components/settings-search-target';
import { IntegrationsView } from '@app/features/settings/connections/integrations-view';
import { AnalyticsContextProvider } from '@app/lib/analytics/analytics-context';
import { PosthogProvider } from '@app/lib/analytics/posthog';
import { ToastRegion } from '@core/component/Toast/ToastRegion';
import { UserContextProvider } from '@core/context/user';
import { queryClient } from '@queries/client';
import { Route, Router } from '@solidjs/router';
import { QueryClientProvider } from '@tanstack/solid-query';
import { ImperativeDialogHost } from '@ui';
import { Suspense } from 'solid-js';
import { render } from 'solid-js/web';

/** The production page and queries; only the network is the test's. */
function Page() {
  return (
    <main class="h-dvh bg-panel text-ink">
      <SettingsSearchTarget result={undefined}>
        <IntegrationsView
          onOpenEmailSettings={() => {}}
          onOpenMacroMcp={() => {}}
          onOpenLocalAgents={() => {}}
        />
      </SettingsSearchTarget>
      <ToastRegion />
    </main>
  );
}

const root = document.getElementById('root');
if (!root) throw new Error('Missing fixture root');
render(
  () => (
    <AnalyticsContextProvider>
      <PosthogProvider>
        <QueryClientProvider client={queryClient}>
          <UserContextProvider>
            <Suspense fallback={<p>Loading identity…</p>}>
              <Router
                root={(props) => (
                  <>
                    {props.children}
                    <ImperativeDialogHost />
                  </>
                )}
              >
                <Route path="*" component={Page} />
              </Router>
            </Suspense>
          </UserContextProvider>
        </QueryClientProvider>
      </PosthogProvider>
    </AnalyticsContextProvider>
  ),
  root
);
