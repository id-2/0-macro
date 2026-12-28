import '../../../src/index.css';
import { MobileSkillsView } from '@app/features/skills/views/mobile/skills-view';
import { AnalyticsContextProvider } from '@app/lib/analytics/analytics-context';
import { PosthogProvider } from '@app/lib/analytics/posthog';
import { UserContextProvider } from '@core/context/user';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { queryClient } from '@queries/client';
import { QueryClientProvider } from '@tanstack/solid-query';
import { Suspense } from 'solid-js';
import { render } from 'solid-js/web';
import { ChatHeaderFixture } from '../whatsapp-linked/split-header-fixture';

// `?history` opens Skills from another page; leaving it is written on <html>.
const onLeave = new URLSearchParams(location.search).has('history')
  ? () => {
      document.documentElement.dataset.left = 'true';
    }
  : undefined;
document.documentElement.dataset.touchDevice = String(isTouchDevice());
queryClient.setDefaultOptions({ queries: { retry: false } });

const root = document.getElementById('root');
if (root)
  render(
    () => (
      <QueryClientProvider client={queryClient}>
        <AnalyticsContextProvider>
          <PosthogProvider>
            <UserContextProvider>
              <div class="relative h-dvh">
                <ChatHeaderFixture onLeave={onLeave}>
                  <Suspense fallback={null}>
                    <MobileSkillsView />
                  </Suspense>
                </ChatHeaderFixture>
              </div>
            </UserContextProvider>
          </PosthogProvider>
        </AnalyticsContextProvider>
      </QueryClientProvider>
    ),
    root
  );
