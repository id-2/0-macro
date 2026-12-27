import { t } from '@app/lib/i18n';
import { match } from 'ts-pattern';
import { type CannotAdd, cannotAddMessage } from './chat';

/** Why adding a group did not happen, in the page's vocabulary. */
export type AddRefusal =
  | { reason: 'not-allowed' }
  | { reason: 'gone' }
  | { reason: 'already-added' }
  | { reason: 'disconnected' }
  | { reason: 'rate-limited' }
  /** DSS's reason this chat can't be in Macro. */
  | { reason: 'cannot-add'; why: CannotAdd }
  | { reason: 'unavailable' }
  /** DSS is behind on this account's WhatsApp work. */
  | { reason: 'busy' }
  /** DSS failed in a way retrying may not fix. */
  | { reason: 'server-error' }
  /** DSS rejected the request; its wording says why. */
  | { reason: 'rejected'; detail: string }
  | { reason: 'signed-out' }
  | { reason: 'unreachable' };

export type AddFailure = { kind: 'add-failed' } & AddRefusal;

/** Specific words for each refusal; never a catch-all. */
export function addFailureMessage(failure: AddRefusal): string {
  return match(failure)
    .with({ reason: 'not-allowed' }, () => t('externalChat.addNotAllowed'))
    .with({ reason: 'gone' }, () => t('externalChat.addGone'))
    .with({ reason: 'already-added' }, () => t('externalChat.addAlready'))
    .with({ reason: 'disconnected' }, () => t('externalChat.addDisconnected'))
    .with({ reason: 'rate-limited' }, () => t('externalChat.addRateLimited'))
    .with({ reason: 'cannot-add' }, ({ why }) => `${cannotAddMessage(why)}.`)
    .with({ reason: 'busy' }, () => t('externalChat.addBusy'))
    .with({ reason: 'server-error' }, () => t('externalChat.addServerError'))
    .with({ reason: 'unavailable' }, () => t('externalChat.addUnavailable'))
    .with({ reason: 'rejected' }, ({ detail }) =>
      t('externalChat.addRejected', { detail })
    )
    .with({ reason: 'signed-out' }, () => t('externalChat.addSignedOut'))
    .with({ reason: 'unreachable' }, () => t('externalChat.addUnreachable'))
    .exhaustive();
}
