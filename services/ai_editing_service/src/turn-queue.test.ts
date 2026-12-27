import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SessionTurn } from './session-turn';
import { TURN_LEASE_MS, TurnQueue } from './turn-queue';

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

describe('TurnQueue', () => {
  it('passes the turn on in the order it was asked for', async () => {
    const queue = new TurnQueue();
    const got: string[] = [];
    expect(await queue.take('a', 1_000)).toBe(true);
    void queue.take('b', 1_000).then(() => got.push('b'));
    void queue.take('c', 1_000).then(() => got.push('c'));

    queue.release('a');
    await vi.advanceTimersByTimeAsync(0);
    expect(got).toEqual(['b']);
    // Only the holder can give it up.
    queue.release('a');
    await vi.advanceTimersByTimeAsync(0);
    expect(got).toEqual(['b']);
    queue.release('b');
    await vi.advanceTimersByTimeAsync(0);
    expect(got).toEqual(['b', 'c']);
  });

  it('gives up waiting, and does not hand that waiter the turn later', async () => {
    const queue = new TurnQueue();
    await queue.take('a', 1_000);
    const b = queue.take('b', 1_000);
    await vi.advanceTimersByTimeAsync(1_000);
    expect(await b).toBe(false);
    queue.release('a');
    expect(await queue.take('c', 1_000)).toBe(true);
  });

  it('takes the turn from a holder that stopped renewing', async () => {
    const queue = new TurnQueue();
    await queue.take('a', 60_000);
    const b = queue.take('b', 60_000);
    let got = false;
    void b.then(() => {
      got = true;
    });

    await vi.advanceTimersByTimeAsync(TURN_LEASE_MS - 1_000);
    expect(queue.renew('a')).toEqual({ held: true, wanted: true });
    await vi.advanceTimersByTimeAsync(TURN_LEASE_MS - 1_000);
    expect(got).toBe(false);
    await vi.advanceTimersByTimeAsync(2_000);
    expect(got).toBe(true);
    expect(queue.renew('a')).toEqual({ held: false, wanted: false });
  });

  it('gives a holder its turn back after a restart', () => {
    expect(new TurnQueue().renew('a')).toEqual({ held: true, wanted: false });
  });
});

describe('SessionTurn', () => {
  function setup() {
    const queue = new TurnQueue();
    const log: string[] = [];
    const session = (name: string, signal?: AbortSignal) =>
      new SessionTurn({
        documentId: 'doc-1',
        signal,
        abandon: () => {},
        turn: {
          take: (holder, waitMs) => queue.take(holder, waitMs),
          renew: async (holder) => queue.renew(holder),
          release: async (holder) => queue.release(holder),
        },
        begin: async () => void log.push(`${name} reads`),
        end: async () => void log.push(`${name} stores`),
      });
    const write = (label: string, ms: number) => async () => {
      log.push(label);
      await new Promise((resolve) => setTimeout(resolve, ms));
    };
    return { log, session, write };
  }

  it('shares the turn between writers of one session, not between sessions', async () => {
    const { log, session, write } = setup();
    const one = session('one');
    const two = session('two');
    void one.run(write('one a', 100));
    void one.run(write('one b', 200));
    void two.run(write('two', 10));

    await vi.advanceTimersByTimeAsync(150);
    expect(log).toEqual(['one reads', 'one a', 'one b']);
    await vi.advanceTimersByTimeAsync(200);
    expect(log.slice(3)).toEqual([
      'one stores',
      'two reads',
      'two',
      'two stores',
    ]);
  });

  it('leaves the queue when its caller goes away', async () => {
    const { log, session, write } = setup();
    void session('one').run(write('one', 1_000));
    await vi.advanceTimersByTimeAsync(0);
    const controller = new AbortController();
    const gone = expect(
      session('two', controller.signal).run(write('two', 0))
    ).rejects.toThrow();
    await vi.advanceTimersByTimeAsync(100);
    controller.abort();
    await gone;
    void session('three').run(write('three', 0));
    await vi.advanceTimersByTimeAsync(1_000);
    expect(log).toEqual([
      'one reads',
      'one',
      'one stores',
      'three reads',
      'three',
      'three stores',
    ]);
  });

  it('keeps the result of a write it could not store, then stops', async () => {
    const queue = new TurnQueue();
    const log: string[] = [];
    const turn = new SessionTurn({
      documentId: 'doc-1',
      turn: {
        take: (holder, waitMs) => queue.take(holder, waitMs),
        renew: async (holder) => queue.renew(holder),
        release: async (holder) => {
          log.push('released');
          queue.release(holder);
        },
      },
      begin: async () => {},
      end: async () => {
        throw new Error('not stored');
      },
      abandon: () => log.push('abandoned'),
    });
    expect(await turn.run(async () => 'ok')).toBe('ok');
    expect(log).toEqual(['abandoned', 'released']);
    await expect(turn.run(async () => 'again')).rejects.toThrow('not stored');
    expect(await queue.take('next', 0)).toBe(true);
  });

  for (const [how, renew] of [
    [
      'another session took its turn over',
      async () => ({ held: false, wanted: false }),
    ],
    [
      'its renewals fail',
      async () => {
        throw new Error('unreachable');
      },
    ],
    ['its renewals hang', () => new Promise<never>(() => {})],
  ] as const) {
    it(`stops writing once ${how}`, async () => {
      const log: string[] = [];
      const queue = new TurnQueue();
      const turn = new SessionTurn({
        documentId: 'doc-1',
        turn: {
          take: (holder, waitMs) => queue.take(holder, waitMs),
          renew,
          release: async (holder) => queue.release(holder),
        },
        begin: async () => {},
        end: async () => {
          log.push('stored');
        },
        abandon: () => log.push('abandoned'),
      });
      const first = turn.run(
        () => new Promise((resolve) => setTimeout(() => resolve('ok'), 20_000))
      );
      let next = false;
      void queue.take('next', 60_000).then(() => {
        next = true;
      });
      await vi.advanceTimersByTimeAsync(14_000);
      expect(log).toEqual(['abandoned']);
      expect(next).toBe(false);
      await vi.advanceTimersByTimeAsync(6_000);
      expect(next).toBe(true);
      expect(await first).toBe('ok');
      expect(log).toEqual(['abandoned']);
      await expect(turn.run(async () => 'again')).rejects.toThrow(
        'lost its turn'
      );
    });
  }

  it('learns that another session waits', async () => {
    const { session, write } = setup();
    const one = session('one');
    void one.run(write('one', 10_000));
    await vi.advanceTimersByTimeAsync(3_000);
    expect(one.wanted).toBe(false);
    void session('two').run(write('two', 0));
    await vi.advanceTimersByTimeAsync(3_000);
    expect(one.wanted).toBe(true);
  });

  it('fails every later write once it could not get a turn', async () => {
    const { log, session, write } = setup();
    void session('one').run(write('one', 300_000));
    await vi.advanceTimersByTimeAsync(0);
    const two = session('two');
    const failed = expect(two.run(write('two', 0))).rejects.toThrow(
      'another edit is still being written'
    );
    await vi.advanceTimersByTimeAsync(120_000);
    await failed;
    await expect(two.run(write('two', 0))).rejects.toThrow(
      two.failure?.message
    );
    expect(log).toEqual(['one reads', 'one']);
  });
});
