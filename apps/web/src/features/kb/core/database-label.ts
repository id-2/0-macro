import { t } from '@app/lib/i18n';
import type { KbDatabase } from '@service-storage/generated/schemas/kbDatabase';

/** The name the backend gives a new account's own Inbox database. */
const SYSTEM_INBOX_NAME = 'Inbox';

/**
 * A database's name as shown. The Inbox database is created by the system, so
 * its default name follows the interface language; a name a person gave stays.
 */
export function kbDatabaseLabel(
  database: Pick<KbDatabase, 'name' | 'isDefaultInbox'>
): string {
  return database.isDefaultInbox && database.name === SYSTEM_INBOX_NAME
    ? t('kb.navInbox')
    : database.name;
}
