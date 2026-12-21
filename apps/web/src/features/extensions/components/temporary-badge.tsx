import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { t } from '@app/lib/i18n';
import { enableExtensionSurfacesV2 } from '@core/constant/featureFlags';
import {
  temporaryEnablesOf,
  useExtensionEffectiveSetQuery,
} from '@queries/extensions/effective-set';
import { Badge, Button } from '@ui';
import { Show } from 'solid-js';

/**
 * "Until HH:MM" on a package an enable turned on for a time, from the
 * service's effective set. `onKeep` adds "Keep enabled", which plans an
 * enable without a time limit.
 */
export function TemporaryBadge(props: {
  packageId: string;
  onKeep?: () => void;
}) {
  const flag = useFeatureFlag(enableExtensionSurfacesV2);
  const query = useExtensionEffectiveSetQuery();
  const temporary = () =>
    flag().enabled
      ? temporaryEnablesOf(query.data).get(props.packageId)
      : undefined;
  return (
    <Show when={temporary()}>
      {(enable) => {
        const until = () =>
          enable().expiresAt.toLocaleTimeString(undefined, {
            hour: '2-digit',
            minute: '2-digit',
          });
        return (
          <span class="flex items-center gap-2" data-testid="temporary-enable">
            <Badge size="xs" variant="secondary">
              {enable().byAgent
                ? t('extensions.temporaryUntilByAgent', { until: until() })
                : t('extensions.temporaryUntil', { until: until() })}
            </Badge>
            <Show when={props.onKeep}>
              {(keep) => (
                <Button
                  type="button"
                  size="sm"
                  variant="secondary"
                  onClick={() => keep()()}
                >
                  {t('extensions.keepEnabled')}
                </Button>
              )}
            </Show>
          </span>
        );
      }}
    </Show>
  );
}
