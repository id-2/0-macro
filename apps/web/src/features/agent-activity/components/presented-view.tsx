import { DashboardToolView } from '@app/features/dynamic-ui/DashboardToolView.lazy';
import type { View } from '@app/features/dynamic-ui/view';
import { t } from '@app/lib/i18n';
import { Telemetry } from '@rox-one/observability';
import { Skeleton } from '@ui/components/Skeleton';
import { ErrorBoundary, Suspense } from 'solid-js';

/**
 * A view the agent presented, drawn under the steps of the run that presented
 * it. Its widgets name the items they show, and the reader loads those with
 * their own access.
 */
export function PresentedView(props: { view: View }) {
  return (
    <ErrorBoundary
      fallback={(err) => {
        Telemetry.error(err, { surface: 'agent-activity-view' });
        return (
          <p class="text-xs text-ink-extra-muted" role="status">
            {t('agentSession.viewUnavailable')}
          </p>
        );
      }}
    >
      <Suspense
        fallback={
          <Skeleton.Root label={t('agentSession.loadingView')}>
            <Skeleton.Box radius="lg" class="h-32 w-full" />
          </Skeleton.Root>
        }
      >
        <DashboardToolView view={props.view} pending={false} />
      </Suspense>
    </ErrorBoundary>
  );
}
