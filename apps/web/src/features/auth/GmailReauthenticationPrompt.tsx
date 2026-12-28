import { calendarBannerLinkIds } from '@app/features/calendar/primitives/calendar-banner-links';
import { t } from '@app/lib/i18n';
import { useKeyedPersistentToasts } from '@core/component/Toast/useKeyedPersistentToasts';
import { useUserId } from '@core/context/user';
import { useAddInboxFlow } from '@core/email-link';
import { reconnectScopes } from '@core/email-link/consent';
import { fireAndForget } from '@core/util/fireAndForget';
import ArrowCounterClockwise from '@icon/system/regular/arrow-counter-clockwise.svg?component-solid';
import CalendarIcon from '@icon/system/regular/calendar.svg';
import EnvelopeIcon from '@icon/system/regular/envelope.svg';
import {
  useEmailLinksQuery,
  useInboxHealthProbeQuery,
} from '@queries/email/link';

/**
 * Surfaces a scope-specific reconnect prompt for every linked inbox whose grant
 * has died, driven by `needs_reauth` from the (already polled) links list. Because
 * the links list includes delegated/shared inboxes, a shared inbox's prompt fans
 * out to every sharer automatically. Replaces the old mount-once, primary-only
 * `/link/gmail/status` check.
 */
export function GmailReauthenticationPrompt() {
  const linksQuery = useEmailLinksQuery();
  const startAddInbox = useAddInboxFlow();
  const userId = useUserId();

  // Probe inbox grants on mount and on window focus so a grant that died while the
  // user was away surfaces here instead of only after the daily refresh.
  useInboxHealthProbeQuery();

  useKeyedPersistentToasts({
    items: () =>
      (linksQuery.isSuccess ? linksQuery.data.links : []).filter(
        (link) =>
          link.needs_reauth &&
          (link.provider !== 'IMAP' || link.rox_id === userId())
      ),
    // "Maybe later" holds for the rest of the day, reloads included. The grant
    // is still dead tomorrow, so a new day asks again.
    key: (link) => `${link.id}:${new Date().toDateString()}`,
    persistKey: 'macro:inbox-reconnect:dismissed',
    itemsLoaded: () => linksQuery.isSuccess && userId() !== undefined,
    // The calendar's banner already offers this same reconnect.
    paused: (link) => calendarBannerLinkIds().includes(link.id),
    toast: (link, dismiss) => ({
      get title() {
        return reconnectScopes(link) === 'gmail_and_calendar'
          ? t('calendarPrompt.reconnectBothTitle')
          : t('calendarPrompt.reconnectInboxTitle');
      },
      icon:
        reconnectScopes(link) === 'gmail_and_calendar'
          ? CalendarIcon
          : EnvelopeIcon,
      color: 'var(--color-failure)',
      titleColor: 'var(--color-failure)',
      get dismissLabel() {
        return t('common.maybeLater');
      },
      content(): string {
        return reconnectScopes(link) === 'gmail_and_calendar'
          ? t('calendarPrompt.reconnectBothContent', {
              email: link.email_address,
            })
          : t('calendarPrompt.reconnectInboxContent', {
              email: link.email_address,
            });
      },
      actions: [
        {
          get label() {
            return t('calendarPrompt.reconnectAction');
          },
          icon: ArrowCounterClockwise,
          onClick: () => {
            // Suppress re-prompting until the inbox recovers; on native the page
            // stays mounted while the OAuth flow runs.
            dismiss();
            fireAndForget(
              startAddInbox({
                scopes: reconnectScopes(link),
                provider: link.provider,
                reconnectLinkId: link.id,
                emailAddress: link.email_address,
              }),
              'add-inbox'
            );
          },
        },
      ],
    }),
  });

  return null;
}
