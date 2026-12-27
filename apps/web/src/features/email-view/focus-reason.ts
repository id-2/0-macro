import { t } from '@app/lib/i18n';
import type { EmailFocus } from '@entity';
import { match } from 'ts-pattern';

type EmailFocusReason = {
  label: string;
  /**
   * Dot color. Only a reason asking the owner to act has one. Follow up is
   * blue, not the accent: the accent can be orange, which reads as Reply
   * needed's amber beside it.
   */
  fill?: string;
};

/**
 * The one reason a Focus row shows: what the owner owes first, then what the
 * mail is, then who it's from. `OTHER` and the categories that keep a thread out
 * of Focus explain nothing, so they show no reason. Neither does a category
 * this build doesn't know, since the server ships separately.
 */
export function emailFocusReason(
  focus: Pick<EmailFocus, 'category' | 'needsReply' | 'needsFollowUp'>
): EmailFocusReason | undefined {
  if (focus.needsReply) {
    return { label: t('mailView.replyNeeded'), fill: 'var(--color-warning)' };
  }

  if (focus.needsFollowUp) {
    return { label: t('mailView.followUp'), fill: 'var(--color-blue)' };
  }

  return match(focus.category)
    .returnType<EmailFocusReason | undefined>()
    .with('CALENDAR', () => ({ label: t('mailView.calendarChange') }))
    .with('CUSTOMER', () => ({ label: t('mailView.customer') }))
    .with('TEAM', () => ({ label: t('mailView.teammate') }))
    .with('KNOWN', () => ({ label: t('mailView.contact') }))
    .with('OTHER', 'OUTREACH', 'AUTOMATED', 'LOW_RELEVANCE', () => undefined)
    .exhaustive(() => undefined);
}
