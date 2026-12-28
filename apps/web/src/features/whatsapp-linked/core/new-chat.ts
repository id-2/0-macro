import { t } from '@app/lib/i18n';
import { match } from 'ts-pattern';
import { type AddRefusal, addFailureMessage } from './add';

/** WhatsApp numbers: a country code first, 7 to 15 digits in all. */
const E164 = /^\+[1-9]\d{6,14}$/;

/**
 * A typed phone number in E.164 (`+<country code><number>`), ignoring
 * spaces, dashes, dots and brackets; `00` counts as `+`. Undefined when it
 * isn't a full international number.
 */
export function normalizePhoneNumber(typed: string): string | undefined {
  const compact = typed.trim().replace(/[\s().-]/g, '');
  const international = compact.startsWith('00')
    ? `+${compact.slice(2)}`
    : compact;
  return E164.test(international) ? international : undefined;
}

/** Why starting a chat with a number did not open one. */
export type NewChatFailure =
  | { reason: 'invalid-number' }
  | { reason: 'not-on-whatsapp'; phoneNumber: string }
  /** WhatsApp did not answer in time, or the connection is down. */
  | { reason: 'no-answer' }
  | { reason: 'lookup-refused'; refusal: AddRefusal }
  | { reason: 'add-refused'; refusal: AddRefusal };

/** Specific words for each failure; never a catch-all. */
export function newChatFailureMessage(failure: NewChatFailure): string {
  return match(failure)
    .with({ reason: 'invalid-number' }, () => t('externalChat.numberInvalid'))
    .with({ reason: 'not-on-whatsapp' }, ({ phoneNumber }) =>
      t('externalChat.numberNotFound', { phoneNumber })
    )
    .with({ reason: 'no-answer' }, () => t('externalChat.numberNoAnswer'))
    .with(
      { reason: 'lookup-refused', refusal: { reason: 'rate-limited' } },
      () => t('externalChat.numberLimited')
    )
    .with({ reason: 'lookup-refused' }, { reason: 'add-refused' }, (failed) =>
      addFailureMessage(failed.refusal)
    )
    .exhaustive();
}
