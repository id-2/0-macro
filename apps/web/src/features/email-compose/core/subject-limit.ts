import { t } from '@app/lib/i18n';
import type { UserProvider } from '@service-email/generated/schemas';
import { subjectLimitChars } from './constants';

export function subjectLimitHint(
  subject: string,
  provider?: UserProvider
): string | undefined {
  const limit = subjectLimitChars(provider);
  if (limit === undefined || subject.length <= limit) return undefined;
  return t('mailCompose.subjectTooLong', { count: subject.length, limit });
}
