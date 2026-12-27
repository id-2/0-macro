import { formatLocale, t } from '@app/lib/i18n';
import { ThrownResultError } from '@core/util/result';
import { RoutineAppsCode } from '@service-scheduled-action/generated/schemas/routineAppsCode';
import { SponsorshipPauseReason } from '@service-scheduled-action/generated/schemas/sponsorshipPauseReason';
import {
  isRoutineAppsError,
  type RoutineAppsError,
} from '@service-scheduled-action/routine-apps';
import { isSponsorshipError } from '@service-scheduled-action/sponsorship';
import { match } from 'ts-pattern';

/**
 * Why the scheduler refused to start a run over its routine's apps, naming
 * them, in the interface language. Undefined for any other failure, and for
 * a refusal that names no app, whose own message says what to do.
 */
export function runRefusalMessage(error: unknown): string | undefined {
  const refusal = routineAppsRefusal(error);
  if (!refusal || refusal.apps.length === 0) return;
  const reason = refusal.reason;
  if (!isRoutineAppsCode(reason)) return refusal.message;
  const params = {
    apps: new Intl.ListFormat(formatLocale(), { type: 'conjunction' }).format(
      refusal.apps
    ),
    count: refusal.apps.length,
  };
  return match(reason)
    .with(RoutineAppsCode.apps_not_connected, () =>
      t('routineMenu.appsNotConnected', params)
    )
    .with(RoutineAppsCode.apps_unsupported, () =>
      t('routineMenu.appsUnsupported', params)
    )
    .exhaustive(() => refusal.message);
}

/** The scheduler's refusal of a run over its routine's apps, if `error` is one. */
export function routineAppsRefusal(
  error: unknown
): RoutineAppsError | undefined {
  if (!(error instanceof ThrownResultError)) return;
  return error.errors.find(isRoutineAppsError);
}

function isRoutineAppsCode(value: string): value is RoutineAppsCode {
  return Object.values(RoutineAppsCode).some((code) => code === value);
}

/**
 * Why the scheduler refused a paid run its payer hasn't agreed to, in the
 * interface language. Undefined for any other failure.
 */
export function sponsorshipRefusalMessage(error: unknown): string | undefined {
  if (!(error instanceof ThrownResultError)) return;
  const refusal = error.errors.find(isSponsorshipError);
  if (!refusal) return;
  const reason = Object.values(SponsorshipPauseReason).find(
    (known) => known === refusal.reason
  );
  return reason ? t(`taskPlan.payment_${reason}`) : refusal.message;
}
