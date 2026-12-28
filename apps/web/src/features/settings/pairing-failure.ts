import { t } from '@app/lib/i18n';
import { thrownResultErrorHasCode } from '@core/util/result';

/**
 * What to tell the user when a pairing code is refused. The error's own
 * message is the HTTP client's ("Resource not found"), so it is never shown.
 */
export function pairingFailureMessage(
  error: unknown,
  fallback: string
): string {
  return thrownResultErrorHasCode(error, 'NOT_FOUND') ||
    thrownResultErrorHasCode(error, 'GONE')
    ? t('settingsMachines.pairingInvalid')
    : fallback;
}
