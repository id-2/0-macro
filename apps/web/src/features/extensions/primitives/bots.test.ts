import { createRoot, createSignal } from 'solid-js';
import { describe, expect, it, vi } from 'vitest';
import type { ExtensionsSource } from '../context/extensions-context';
import { createFakeBots, INBOX_ID } from '../tests/fake-bots';
import { createFakeExtensionsService } from '../tests/fake-source';
import { PROFILES } from '../tests/fixtures';
import { createBotStore } from './bots';

const origin = { botId: 'old', templateId: INBOX_ID, withdrawn: false };

function setup(
  fake = createFakeBots(),
  configure?: (source: ExtensionsSource) => void
) {
  return createRoot((dispose) => {
    const source = fake.over(createFakeExtensionsService().source);
    configure?.(source);
    const opened = vi.fn();
    const store = createBotStore(
      {
        bots: fake.bots,
        source,
        language: () => 'en',
        device: 'web',
        newOperationId: () => 'op',
      },
      {
        templateId: () => INBOX_ID,
        query: () => '',
        profiles: () => PROFILES.profiles,
      },
      opened
    );
    return { store, dispose, opened };
  });
}

function gate() {
  let release!: () => void;
  const waiting = new Promise<void>((resolve) => {
    release = resolve;
  });
  return { release, waiting };
}

describe('template installation', () => {
  it('permits reinstallation after a confirmed deletion', async () => {
    const fake = createFakeBots({
      own: [{ id: 'old', name: 'Mail', handle: 'mail' }],
      installed: [origin],
    });
    const { store, opened, dispose } = setup(fake);
    expect(store.install().t).toBe('owned');
    fake.setOwn([]);
    await vi.waitFor(() => expect(store.install().t).toBe('review'));
    await store.confirm();
    expect(fake.calls.apply).toHaveLength(1);
    expect(opened).toHaveBeenCalledExactlyOnceWith({
      id: 'bot-1',
      name: 'Letter Sorter',
      handle: 'inbox',
    });
    dispose();
  });

  it('keeps installed rows and retries a failed directory read', () => {
    const fake = createFakeBots({ installed: [origin] });
    const [offline, setOffline] = createSignal(true);
    const own = fake.bots.own();
    fake.bots.own = () => ({
      ...own,
      data: () => (offline() ? undefined : own.data()),
      failure: () =>
        offline() ? { code: 'unknown', retryable: true } : undefined,
      retry: () => setOffline(false),
    });
    const { store, dispose } = setup(fake);
    expect(store.installed()[0]?.name).toBe('Letter Sorter');
    expect(store.install().t).toBe('owned');
    expect(store.list().t).toBe('error');
    store.retry();
    expect(store.list().t).toBe('ready');
    expect(store.installed()).toEqual([]);
    expect(fake.calls.apply).toEqual([]);
    dispose();
  });

  it('blocks confirmation until the installation list recovers', async () => {
    const fake = createFakeBots();
    const [offline, setOffline] = createSignal(true);
    const installed = fake.bots.installed();
    fake.bots.installed = () => ({
      ...installed,
      data: () => (offline() ? undefined : installed.data()),
      failure: () =>
        offline() ? { code: 'unknown', retryable: true } : undefined,
      retry: () => setOffline(false),
    });
    const { store, dispose } = setup(fake);
    await vi.waitFor(() => expect(fake.calls.plan).toHaveLength(1));
    expect(store.install().t).toBe('error');
    await store.confirm();
    expect(fake.calls.apply).toHaveLength(0);
    store.retry();
    await vi.waitFor(() => expect(store.install().t).toBe('review'));
    dispose();
  });

  it('ignores a late identity read after another sign-in', async () => {
    const fake = createFakeBots();
    const started = gate();
    const pending = gate();
    fake.bots.read = async () => {
      started.release();
      await pending.waiting;
      return undefined;
    };
    const { store, opened, dispose } = setup(fake);
    await vi.waitFor(() => expect(store.install().t).toBe('review'));
    const install = store.confirm();
    await started.waiting;
    fake.setSession(1);
    pending.release();
    await install;
    expect(opened).not.toHaveBeenCalled();
    dispose();
  });

  it('ignores an older apply after signing in again', async () => {
    const fake = createFakeBots();
    const started = gate();
    const pending = gate();
    const { store, opened, dispose } = setup(fake, (source) => {
      const apply = source.apply;
      source.apply = async (plan) => {
        if (plan.planId === 'bot-plan-1') {
          started.release();
          await pending.waiting;
        }
        return apply(plan);
      };
    });
    await vi.waitFor(() => expect(store.install().t).toBe('review'));
    const first = store.confirm();
    await started.waiting;
    fake.setSession(1);
    await vi.waitFor(() => expect(store.install().t).toBe('review'));
    await store.confirm();
    pending.release();
    await first;
    expect(fake.calls.apply).toEqual(['bot-plan-2', 'bot-plan-1']);
    expect(opened).toHaveBeenCalledTimes(1);
    dispose();
  });

  it('only acts on the latest status check', async () => {
    const fake = createFakeBots();
    fake.next.apply = 'lost';
    const pending = gate();
    const { store, opened, dispose } = setup(fake, (source) => {
      const status = source.operation;
      let calls = 0;
      source.operation = async (plan) => {
        if (++calls === 1) await pending.waiting;
        return status(plan);
      };
    });
    await vi.waitFor(() => expect(store.install().t).toBe('review'));
    await store.confirm();
    expect(store.install().t).toBe('unknown');
    const first = store.checkStatus();
    await store.checkStatus();
    pending.release();
    await first;
    expect(opened).toHaveBeenCalledTimes(1);
    expect(fake.calls.apply).toHaveLength(1);
    dispose();
  });
});
