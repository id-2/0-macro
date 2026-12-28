import { describe, expect, it } from 'vitest';
import {
  isAllowedHandle,
  mailboxAddress,
  normalizeMailboxHandle,
  profileUrl,
  ROX_MAIL_DOMAIN,
} from './mailbox-handle';

describe('mailbox handles', () => {
  it('accepts ada and rejects invalid or reserved forms', () => {
    expect(isAllowedHandle('ada')).toBe(true);
    for (const handle of ['ab', 'admin', 'ada@example.com', '..ada']) {
      expect(isAllowedHandle(handle)).toBe(false);
    }
  });

  it('rejects rox-one-web routes and service paths', () => {
    for (const route of [
      'app',
      'login',
      'account',
      'docs',
      'api',
      'download',
      'privacy',
      'terms',
      'pricing',
      'support',
      'status',
      'posts',
      'calls',
      'tasks',
      'calendar',
      'forms',
      'crm',
      'spreadsheets',
      'agents',
      'canvas',
      'routines',
      'github',
      'partners',
      'skills',
      'documents',
      'jobs',
      'drive',
      'email',
      'channels',
      'snippets',
      'databases',
      'booking-links',
      'delete-account',
      'replace-apps',
    ]) {
      expect(isAllowedHandle(route)).toBe(false);
    }
  });

  it('normalizes ASCII only and checks system names after trimming', () => {
    expect(isAllowedHandle('  Ada.LOVELACE ')).toBe(true);
    expect(mailboxAddress(' Ada ')).toBe(`ada@${ROX_MAIL_DOMAIN}`);
    expect(profileUrl(' Ada.LOVELACE ')).toBe('https://rox.one/@ada.lovelace');
    for (const name of [
      ' STATS ',
      'ChangeLog',
      'constructor',
      'Kate',
      'rox.one',
    ]) {
      expect(isAllowedHandle(name)).toBe(false);
    }
  });

  it('trims Rust whitespace only at the edges of the input', () => {
    const spaces = ' '.repeat(32_000);
    expect(normalizeMailboxHandle('\u0085Ada\u3000')).toBe('ada');
    expect(normalizeMailboxHandle('\uFEFFAda')).toBe('\uFEFFada');
    expect(normalizeMailboxHandle(spaces)).toBe('');
    expect(normalizeMailboxHandle('Ada' + spaces + 'Z')).toBe(
      'ada' + spaces + 'z'
    );
    expect(normalizeMailboxHandle('KATE')).toBe('Kate');
  });

  it('uses the first-party domain', () => {
    expect(ROX_MAIL_DOMAIN).toBe('rox.one');
    expect(mailboxAddress('ada')).toBe(`ada@${ROX_MAIL_DOMAIN}`);
  });
});
