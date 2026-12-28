import { createRoot, createSignal } from 'solid-js';
import { describe, expect, it, vi } from 'vitest';
import { createDmOpener } from './dm-opener';

function setup() {
  return createRoot((dispose) => {
    const [card, setCard] = createSignal('original');
    const [session, setSession] = createSignal(0);
    const request = vi.fn(async (recipient: string) => ({
      channel_id: recipient,
    }));
    const show = vi.fn();
    const failed = vi.fn();
    const ready = vi.fn();
    const open = createDmOpener({
      account: () => ({ userId: 'owner', session: session() }),
      isCurrent: (owner) => owner.session === session(),
      view: card,
      request,
      show,
      failed,
    });
    return { dispose, open, show, failed, ready, request, setCard, setSession };
  });
}

describe('opening a persona chat', () => {
  it('keeps setup open for retry on a current failure', async () => {
    const view = setup();
    view.request.mockRejectedValueOnce(new Error('offline'));
    await view.open('bot', view.ready);
    expect(view.request).toHaveBeenCalledExactlyOnceWith('bot|bot');
    expect(view.failed).toHaveBeenCalledExactlyOnceWith('bot');
    expect(view.show).not.toHaveBeenCalled();
    expect(view.ready).not.toHaveBeenCalled();
    await view.open('bot', view.dispose);
    expect(view.show).toHaveBeenCalledExactlyOnceWith('bot|bot');
  });

  it.each(['account', 'back', 'reopen', 'dispose'])(
    'ignores late success and failure after %s',
    async (move) => {
      for (const fails of [true, false]) {
        const view = setup();
        if (fails) view.request.mockRejectedValueOnce(new Error('offline'));
        const pending = view.open('a', view.ready);
        if (move === 'account') view.setSession(1);
        if (move === 'dispose') view.dispose();
        if (move === 'back' || move === 'reopen') view.setCard('gallery');
        if (move === 'reopen') view.setCard('original');
        await pending;
        expect(view.show).not.toHaveBeenCalled();
        expect(view.failed).not.toHaveBeenCalled();
        expect(view.ready).not.toHaveBeenCalled();
        if (move !== 'dispose') view.dispose();
      }
    }
  );

  it('only opens the most recent request', async () => {
    const view = setup();
    await Promise.all([view.open('a'), view.open('b', view.ready)]);
    expect(view.ready).toHaveBeenCalledTimes(1);
    expect(view.show).toHaveBeenCalledExactlyOnceWith('bot|b');
    view.dispose();
  });
});
