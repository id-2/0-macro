import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { Telemetry } from '@rox-one/observability';
import { openDialog } from '@ui';
import { ResultAsync } from 'neverthrow';

/** Loads the window, which is not part of the startup bundle. */
export const loadDailyBriefWindow = () => import('./daily-brief-window');

/** Opens today's brief over the current page, once however often it is asked. */
export const openDailyBrief = (
  trigger: 'command' | 'menu' | 'schedule'
): Promise<void> =>
  Telemetry.span('daily_brief.open_window', async (span) => {
    span.setAttr('daily_brief.trigger', trigger);
    const loaded = await ResultAsync.fromPromise(
      loadDailyBriefWindow(),
      (error) => error
    );
    if (loaded.isErr()) {
      span.error(loaded.error);
      toast.failure(t('dailyBrief.openFailed'));
      return;
    }
    openDialog(loaded.value.DailyBriefWindow, {}, { key: 'daily-brief' });
  });
