import { createRoot, createSignal } from 'solid-js';
import { describe, expect, it, vi } from 'vitest';
import type { BriefState } from '../core/schedule';
import { createDayClaim } from './day-claim';

vi.mock('@core/util/fireAndForget', () => ({
  fireAndForget: async (work: Promise<unknown>) => {
    await Promise.allSettled([work]);
  },
}));

const settings = { enabled: true, showAt: 9 * 60, hiddenSources: [] };
const at = (hour: number, minute = 0) => new Date(2026, 11, 28, hour, minute);
/** Lets a claim that was already answered open the window. */
const settle = async () => {
  for (let turn = 0; turn < 5; turn += 1) await Promise.resolve();
};

function setup(options: {
  now?: Date;
  claim?: () => Promise<boolean>;
  suits?: () => boolean;
}) {
  const open = vi.fn();
  const claim = vi.fn(options.claim ?? (async () => true));
  const [state, setState] = createSignal<BriefState>();
  const [now, setNow] = createSignal(options.now ?? at(10));
  const dispose = createRoot((disposeRoot) => {
    createDayClaim({
      state,
      now,
      suits: options.suits ?? (() => true),
      claim,
      onGranted: open,
    });
    return disposeRoot;
  });
  return { open, claim, setState, setNow, dispose };
}

describe('createDayClaim', () => {
  it('opens after the server gave this window the day', async () => {
    const brief = setup({});
    expect(brief.claim).not.toHaveBeenCalled();

    brief.setState({ settings });
    await settle();
    expect(brief.claim).toHaveBeenCalledWith('2026-12-28');
    expect(brief.open).toHaveBeenCalledOnce();
    brief.dispose();
  });

  it('stays closed when another window has the day', async () => {
    const brief = setup({ claim: async () => false });
    brief.setState({ settings });
    await settle();
    expect(brief.open).not.toHaveBeenCalled();
    brief.dispose();
  });

  it('waits for the time, and for a moment that suits', async () => {
    let free = false;
    const brief = setup({ now: at(8), suits: () => free });
    brief.setState({ settings });
    brief.setNow(at(9));
    await settle();
    expect(brief.claim).not.toHaveBeenCalled();

    free = true;
    brief.setNow(at(9, 1));
    await settle();
    expect(brief.open).toHaveBeenCalledOnce();
    brief.dispose();
  });

  it('asks once while an answer is on its way', async () => {
    let answer = (_claimed: boolean) => {};
    const brief = setup({
      claim: () =>
        new Promise<boolean>((resolve) => {
          answer = resolve;
        }),
    });
    brief.setState({ settings });
    brief.setNow(at(10, 1));
    expect(brief.claim).toHaveBeenCalledOnce();
    answer(true);
    await settle();
    expect(brief.open).toHaveBeenCalledOnce();
    brief.dispose();
  });

  it('keeps a granted day for a moment that suits, but not past it', async () => {
    let free = true;
    const claim = async () => {
      free = false;
      return true;
    };
    const brief = setup({ claim, suits: () => free });
    brief.setState({ settings });
    await settle();
    brief.setNow(at(10, 1));
    expect(brief.open).not.toHaveBeenCalled();

    free = true;
    brief.setNow(at(10, 2));
    expect(brief.open).toHaveBeenCalledOnce();
    brief.dispose();

    free = true;
    const late = setup({ claim, suits: () => free });
    late.setState({ settings });
    await settle();
    free = true;
    late.setNow(new Date(2026, 11, 29, 8));
    expect(late.open).not.toHaveBeenCalled();
    late.dispose();
  });

  it('leaves a failing server alone for a while, then tries again', async () => {
    const brief = setup({
      claim: vi
        .fn<() => Promise<boolean>>()
        .mockRejectedValueOnce(new Error('offline'))
        .mockResolvedValue(true),
    });
    brief.setState({ settings });
    await settle();
    brief.setNow(at(10, 1));
    await settle();
    expect(brief.claim).toHaveBeenCalledOnce();
    expect(brief.open).not.toHaveBeenCalled();

    brief.setNow(at(10, 6));
    await settle();
    expect(brief.open).toHaveBeenCalledOnce();
    brief.dispose();
  });
});
