import { describe, expect, it } from 'vitest';
import { agentGraphListing, installState } from '../tests/fixtures';
import {
  CARD_STATES,
  type CardState,
  cardState,
  type PrimaryAction,
  primaryAction,
  primaryDisabled,
  secondaryActions,
} from './card-state';
import type { ExtensionListing, InstallState } from './types';

type Row = {
  expected: CardState;
  listing: ExtensionListing;
  state: InstallState | null;
  action: PrimaryAction;
};

const listing = agentGraphListing();
const ROWS: Row[] = [
  {
    expected: 'revoked',
    // Revoked and still active: removal wins over "Open".
    listing: { ...listing, revocation: { reason: { en: 'Key leaked' } } },
    state: installState(),
    action: 'remove',
  },
  {
    expected: 'no-access',
    listing,
    state: installState({ policy: { allowed: false } }),
    action: 'none',
  },
  {
    expected: 'unsupported',
    listing: {
      ...listing,
      platforms: [{ platform: 'macos', support: 'full' }],
    },
    state: null,
    action: 'install',
  },
  { expected: 'not-installed', listing, state: null, action: 'install' },
  {
    expected: 'faulty',
    listing,
    state: installState({
      health: { status: 'failed', code: 'activate_threw' },
    }),
    action: 'recheck',
  },
  {
    expected: 'restart-pending',
    listing,
    state: installState({ restartPending: { reason: 'client_reload' } }),
    action: 'restart',
  },
  {
    expected: 'needs-connection',
    listing,
    state: installState({ missingConnections: ['github'] }),
    action: 'connect',
  },
  {
    expected: 'update-available',
    listing,
    state: installState({
      update: { version: '1.3.0', compatible: true, widens: false },
    }),
    action: 'update',
  },
  {
    expected: 'installed-off',
    listing,
    state: installState({ enabled: false }),
    action: 'enable',
  },
  { expected: 'active', listing, state: installState(), action: 'open' },
];

describe('cardState', () => {
  it('covers each of the ten states once', () => {
    expect(ROWS.map((row) => row.expected)).toEqual([...CARD_STATES]);
  });

  for (const row of ROWS) {
    it(`${row.expected} offers ${row.action}`, () => {
      const state = cardState(row.listing, row.state, 'web');
      expect(state).toBe(row.expected);
      expect(primaryAction(state)).toBe(row.action);
    });
  }

  it('disables Install on an unsupported device', () => {
    const state = cardState(ROWS[2]!.listing, null, 'web');
    expect(primaryDisabled(state)).toBe(true);
    expect(primaryDisabled('not-installed')).toBe(false);
  });

  it('keeps partial support installable', () => {
    const partial: ExtensionListing = {
      ...listing,
      platforms: [{ platform: 'web', support: 'partial' }],
    };
    expect(cardState(partial, null, 'web')).toBe('not-installed');
  });

  it('marks an incompatible build unsupported', () => {
    const old: ExtensionListing = {
      ...listing,
      compat: { ok: false, reason: { en: 'Needs Rox 2.4' } },
    };
    expect(cardState(old, null, 'web')).toBe('unsupported');
  });

  it('offers rollback on a faulty card only with a previous release', () => {
    expect(
      secondaryActions('faulty', installState({ canRollback: true }))
    ).toContain('rollback');
    expect(
      secondaryActions('faulty', installState({ canRollback: false }))
    ).not.toContain('rollback');
  });
});
