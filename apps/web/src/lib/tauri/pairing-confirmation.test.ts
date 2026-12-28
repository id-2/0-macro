import { createRoot } from 'solid-js';
import { describe, expect, it } from 'vitest';
import type { MacrodStatus } from './macrod';
import { createPairingConfirmation } from './pairing-confirmation';

function status(
  phase: MacrodStatus['phase'],
  pairingCode: string | null = null
): MacrodStatus {
  return {
    phase,
    agentId: null,
    agentName: null,
    workspace: null,
    pairingCode,
    pairingExpiresAt: null,
    harnessId: null,
    lastError: null,
  };
}

/** A daemon and an account that record what the confirmation did to them. */
async function setup(snapshot: MacrodStatus) {
  const seen = { approved: [] as string[], stops: 0, failures: 0 };
  let refuse = false;
  let signedIn: string | undefined = 'user-1';
  let emit: (next: MacrodStatus) => void = () => {};
  const { pairing, dispose } = createRoot((dispose) => ({
    dispose,
    pairing: createPairingConfirmation({
      status: async () => snapshot,
      onStatus: async (callback) => {
        emit = callback;
        return () => {};
      },
      stop: async () => {
        seen.stops += 1;
      },
      shownUserId: () => 'user-1',
      fetchUserId: async () => signedIn,
      approve: async (code) => {
        if (refuse) throw new Error('offline');
        seen.approved.push(code);
      },
      onApproveFailed: () => {
        seen.failures += 1;
      },
    }),
  }));
  // Let the subscription and the first snapshot settle.
  for (let i = 0; i < 5; i++) await Promise.resolve();
  return {
    pairing,
    seen,
    dispose,
    emit: (next: MacrodStatus) => emit(next),
    setRefuse: (value: boolean) => {
      refuse = value;
    },
    setSignedIn: (value: string | undefined) => {
      signedIn = value;
    },
  };
}

describe('createPairingConfirmation', () => {
  it('approves a pairing that was already open only once the user connects', async () => {
    const { pairing, seen, dispose } = await setup(
      status('pairing', 'ABCD-1234')
    );

    expect(pairing.code()).toBe('ABCD-1234');
    expect(seen.approved).toEqual([]);

    await pairing.connect();
    await pairing.connect();

    expect(seen.approved).toEqual(['ABCD-1234']);
    expect(pairing.pending()).toBe(true);
    dispose();
  });

  it('asks again when the daemon pairs anew', async () => {
    const { pairing, seen, emit, dispose } = await setup(
      status('pairing', 'AAAA-1111')
    );
    await pairing.connect();

    emit(status('running'));
    expect(pairing.code()).toBeUndefined();

    emit(status('pairing', 'BBBB-2222'));
    expect(pairing.code()).toBe('BBBB-2222');
    expect(pairing.pending()).toBe(false);
    expect(seen.approved).toEqual(['AAAA-1111']);
    dispose();
  });

  it('stops the daemon without approving when the user declines', async () => {
    const { pairing, seen, dispose } = await setup(
      status('pairing', 'ABCD-1234')
    );

    await pairing.decline();

    expect(seen).toMatchObject({ approved: [], stops: 1 });
    expect(pairing.code()).toBeUndefined();
    dispose();
  });

  it('approves nothing when another account signed in meanwhile', async () => {
    const { pairing, seen, setSignedIn, dispose } = await setup(
      status('pairing', 'ABCD-1234')
    );

    for (const other of ['user-2', undefined]) {
      setSignedIn(other);
      await pairing.connect();
    }

    expect(seen).toMatchObject({ approved: [], failures: 2 });
    expect(pairing.pending()).toBe(false);
    dispose();
  });

  it('keeps the question open after a failed approval', async () => {
    const { pairing, seen, setRefuse, dispose } = await setup(
      status('pairing', 'ABCD-1234')
    );
    setRefuse(true);
    await pairing.connect();

    expect(seen.failures).toBe(1);
    expect(pairing.pending()).toBe(false);

    setRefuse(false);
    await pairing.connect();
    expect(seen.approved).toEqual(['ABCD-1234']);
    dispose();
  });
});
