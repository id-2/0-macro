import { SyncStatus } from '@service-email/generated/schemas/syncStatus';
import { describe, expect, it } from 'vitest';
import { emailConnectionState } from './email-connection-state';

const inbox = (
  sync_status: SyncStatus,
  overrides: { needs_reauth?: boolean; removing?: boolean } = {}
) => ({ needs_reauth: false, removing: false, sync_status, ...overrides });

const loaded = (links: ReturnType<typeof inbox>[]) =>
  emailConnectionState({ pending: false, failed: false, links });

describe('emailConnectionState', () => {
  it('never calls inboxes it has not read disconnected', () => {
    expect(
      emailConnectionState({ pending: true, failed: false, links: [] })
    ).toBe('checking');
    expect(
      emailConnectionState({ pending: false, failed: true, links: [] })
    ).toBe('unknown');
    expect(loaded([])).toBe('not-connected');
  });

  it('reports the inbox that needs the user most', () => {
    const healthy = inbox(SyncStatus.UP_TO_DATE);
    const syncing = inbox(SyncStatus.SYNCING);
    const failing = inbox(SyncStatus.ERROR);
    const gone = inbox(SyncStatus.MAILBOX_UNAVAILABLE);
    const expired = inbox(SyncStatus.UP_TO_DATE, { needs_reauth: true });

    expect(loaded([healthy])).toBe('connected');
    expect(loaded([healthy, inbox(SyncStatus.INACTIVE)])).toBe('sync-off');
    expect(loaded([healthy, syncing])).toBe('syncing');
    expect(loaded([syncing, failing])).toBe('sync-error');
    expect(loaded([failing, gone])).toBe('mailbox-unavailable');
    expect(loaded([gone, expired])).toBe('reconnect');
  });

  it('keeps removal apart from sync', () => {
    const removing = inbox(SyncStatus.SYNCING, { removing: true });
    expect(loaded([removing])).toBe('removing');
    expect(loaded([removing, inbox(SyncStatus.UP_TO_DATE)])).toBe('connected');
  });
});
