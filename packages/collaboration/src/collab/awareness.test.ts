import type { PeerID } from 'loro-crdt';
import { createRoot } from 'solid-js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createAwareness } from './awareness';

const codec = {
  encode: (value: string) => value,
  decode: (value: string) => value,
};
// Awareness signals update in a microtask after the store changes.
const flush = () => Promise.resolve();

describe('awareness activity', () => {
  const disposers: Array<() => void> = [];
  afterEach(() => {
    for (const dispose of disposers.splice(0)) dispose();
    vi.useRealTimers();
  });

  function peer(peerId: string, userId: string, timeout = 5_000) {
    return createRoot((dispose) => {
      disposers.push(dispose);
      return createAwareness(peerId as PeerID, userId, codec, { timeout });
    });
  }

  it('shows a peer that publishes only an activity, with its selection kept', async () => {
    // A receiver keeps the newest state by timestamp; step the clock between sends.
    vi.useFakeTimers();
    const alice = peer('1', 'alice');
    const bob = peer('2', 'bob');

    alice.updateLocalActivity('reading');
    bob.importRemoteAwareness(alice.getEncodedLocalAwareness());
    await flush();
    expect(bob.remote()).toEqual([
      expect.objectContaining({
        user: expect.objectContaining({ userId: 'alice' }),
        selection: undefined,
        activity: 'reading',
      }),
    ]);

    vi.advanceTimersByTime(10);
    alice.updateLocalAwareness('caret');
    alice.updateLocalActivity('editing');
    bob.importRemoteAwareness(alice.getEncodedLocalAwareness());
    await flush();
    expect(bob.remote()[0]).toMatchObject({
      selection: 'caret',
      activity: 'editing',
    });

    // A cursor move keeps the published activity.
    vi.advanceTimersByTime(10);
    alice.updateLocalAwareness('moved');
    bob.importRemoteAwareness(alice.getEncodedLocalAwareness());
    await flush();
    expect(bob.remote()[0]).toMatchObject({
      selection: 'moved',
      activity: 'editing',
    });
  });

  it('keeps an idle peer present only while it republishes its activity', async () => {
    vi.useFakeTimers();
    const alice = peer('1', 'alice', 1_000);
    const bob = peer('2', 'bob', 1_000);
    const present = async () => {
      await flush();
      return bob.remote().some((state) => state.user.userId === 'alice');
    };

    alice.updateLocalActivity('reading');
    bob.importRemoteAwareness(alice.getEncodedLocalAwareness());
    expect(await present()).toBe(true);

    for (let beat = 0; beat < 3; beat++) {
      vi.advanceTimersByTime(800);
      alice.updateLocalActivity('reading');
      bob.importRemoteAwareness(alice.getEncodedLocalAwareness());
    }
    expect(await present()).toBe(true);

    vi.advanceTimersByTime(2_000);
    expect(await present()).toBe(false);
  });

  it('drops the caret but keeps the peer when its selection is cleared', async () => {
    vi.useFakeTimers();
    const alice = peer('1', 'alice');
    const bob = peer('2', 'bob');
    alice.updateLocalAwareness('caret');
    alice.updateLocalActivity('commenting');
    bob.importRemoteAwareness(alice.getEncodedLocalAwareness());

    vi.advanceTimersByTime(10);
    alice.clearLocalSelection();
    bob.importRemoteAwareness(alice.getEncodedLocalAwareness());
    await flush();
    expect(bob.remote()).toEqual([
      expect.objectContaining({ selection: undefined, activity: 'commenting' }),
    ]);
  });

  it('does not notify readers when a peer republishes the same state', async () => {
    vi.useFakeTimers();
    const alice = peer('1', 'alice');
    const bob = peer('2', 'bob');
    alice.updateLocalAwareness('caret');
    alice.updateLocalActivity('reading');
    bob.importRemoteAwareness(alice.getEncodedLocalAwareness());
    await flush();
    const first = bob.remote();

    vi.advanceTimersByTime(1_000);
    alice.updateLocalActivity('reading');
    bob.importRemoteAwareness(alice.getEncodedLocalAwareness());
    await flush();
    expect(bob.remote()).toBe(first);

    vi.advanceTimersByTime(1_000);
    alice.updateLocalActivity('editing');
    bob.importRemoteAwareness(alice.getEncodedLocalAwareness());
    await flush();
    expect(bob.remote()[0]?.activity).toBe('editing');
  });

  it('ignores an activity it does not know', async () => {
    const bob = peer('2', 'bob');
    // A newer or hostile client can put anything on the wire.
    const sender = peer('1', 'mallory');
    sender.updateLocalActivity('dancing' as never);
    bob.importRemoteAwareness(sender.getEncodedLocalAwareness());
    await flush();
    expect(bob.remote()[0]).toMatchObject({ user: { userId: 'mallory' } });
    expect(bob.remote()[0]?.activity).toBeUndefined();
  });
});
