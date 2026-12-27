import { describe, expect, it } from 'vitest';
import type { WhatsAppHealth } from '../../whatsapp-linked/core/account';
import { connectionState } from './connection-state';

const account = (health: WhatsAppHealth) => ({
  generation: 1,
  phone: undefined,
  health,
});

describe('connectionState', () => {
  it('never calls an account it could not read disconnected', () => {
    expect(connectionState({ isPending: true, account: undefined })).toBe(
      'checking'
    );
    expect(connectionState({ isPending: false, account: undefined })).toBe(
      'unknown'
    );
  });

  it.each([
    ['connected', 'connected'],
    ['logged_out', 'signed-out'],
    ['disconnected', 'not-connected'],
    ['pairing', 'not-connected'],
  ] as const)('reads a %s account as %s', (health, state) => {
    expect(
      connectionState({ isPending: false, account: account(health) })
    ).toBe(state);
  });

  it('is not connected when no account was ever linked', () => {
    expect(connectionState({ isPending: false, account: null })).toBe(
      'not-connected'
    );
  });
});
