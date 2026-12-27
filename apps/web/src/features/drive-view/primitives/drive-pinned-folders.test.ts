import type { Favorite } from '@service-storage/generated/schemas/favorite';
import { createRoot, createSignal } from 'solid-js';
import { describe, expect, it, vi } from 'vitest';
import { createDrivePinnedFolders } from './drive-pinned-folders';

const favorite = (entityId: string): Favorite => ({
  entityId,
  entityType: 'project',
  sortOrder: 0,
  createdAt: '2026-01-01T00:00:00Z',
});

const FOLDERS = ['a', 'b', 'c'].map((id) => ({ id, name: id }));

/** An account that saves every pin except the ones told to fail or wait. */
function setup(options: {
  browser: string[];
  account?: string[];
  fails?: string[];
  queued?: string[];
}) {
  const onError = vi.fn();
  return createRoot((dispose) => {
    const [favorites, setFavorites] = createSignal(
      (options.account ?? []).map(favorite)
    );
    const [browserPins, setBrowserPins] = createSignal<string[]>(
      options.browser
    );
    const pins = createDrivePinnedFolders({
      folders: () => FOLDERS,
      favorites,
      browserPins,
      setBrowserPins,
      add: async (id) => {
        if (options.fails?.includes(id)) throw new Error('refused');
        if (options.queued?.includes(id)) return { kind: 'queued' };
        setFavorites((list) => [...list, favorite(id)]);
        return { kind: 'confirmed' };
      },
      remove: async (id) => {
        setFavorites((list) => list.filter((item) => item.entityId !== id));
        return { kind: 'confirmed' };
      },
      onError,
    });
    const account = () => favorites().map((item) => item.entityId);
    return { pins, account, browserPins, onError, dispose };
  });
}

describe('createDrivePinnedFolders', () => {
  it('moves the pins of this browser to the account', async () => {
    const { pins, account, browserPins, dispose } = setup({
      browser: ['a', 'b'],
      account: ['b'],
    });
    await vi.waitFor(() => expect(browserPins()).toEqual([]));
    expect(account()).toEqual(['b', 'a']);
    expect(pins.ids()).toEqual(['b', 'a']);
    dispose();
  });

  it('keeps a pin that was not saved, and still shows it', async () => {
    const { pins, account, browserPins, dispose } = setup({
      browser: ['a', 'b', 'gone', 'c'],
      fails: ['a'],
      queued: ['b'],
    });
    await vi.waitFor(() => expect(account()).toEqual(['c']));
    expect(browserPins()).toEqual(['a', 'b', 'gone']);
    expect(pins.isPinned('a')).toBe(true);
    dispose();
  });

  it('unpins from both places', async () => {
    const { pins, account, browserPins, dispose } = setup({
      browser: ['a'],
      account: ['b'],
      fails: ['a'],
    });
    await pins.toggle('a');
    await pins.toggle('b');
    expect(browserPins()).toEqual([]);
    expect(account()).toEqual([]);
    expect(pins.ids()).toEqual([]);
    dispose();
  });

  it('reports a pin that could not be saved', async () => {
    const { pins, onError, dispose } = setup({ browser: [], fails: ['a'] });
    await pins.toggle('a');
    expect(pins.isPinned('a')).toBe(false);
    expect(onError).toHaveBeenCalledOnce();
    dispose();
  });
});
