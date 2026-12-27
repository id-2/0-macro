import { t } from '@app/lib/i18n';
import { describe, expect, it } from 'vitest';
import { kbDatabaseLabel } from './database-label';

describe('kbDatabaseLabel', () => {
  it('translates only the untouched system Inbox', () => {
    expect(kbDatabaseLabel({ name: 'Inbox', isDefaultInbox: true })).toBe(
      t('kb.navInbox')
    );
    expect(kbDatabaseLabel({ name: 'Research', isDefaultInbox: true })).toBe(
      'Research'
    );
    expect(kbDatabaseLabel({ name: 'Inbox', isDefaultInbox: false })).toBe(
      'Inbox'
    );
  });
});
