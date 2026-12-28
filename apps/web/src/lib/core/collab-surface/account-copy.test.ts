import 'fake-indexeddb/auto';
import {
  findUnownedEdits,
  openAccountCopy,
} from '@rox-one/collaboration/collab/account-copy';
import type { RawUpdate } from '@rox-one/collaboration/collab/shared';
import {
  BrowserWALStore,
  LORO_WAL_DB_NAME,
} from '@rox-one/collaboration/collab/wal';
import { describe, expect, it, vi } from 'vitest';
import { type AskIfOwn, offerUnownedEdits } from './account-copy';

async function storeUnowned(documentId: string) {
  await new BrowserWALStore<RawUpdate>(LORO_WAL_DB_NAME, documentId).append(
    new Uint8Array([1])
  );
}

const ownEdits = (documentId: string) =>
  openAccountCopy(documentId, 'me').wal.getAll();

describe('offering unsent edits without an owner', () => {
  it('leaves them stored and unsent when the person declines, and asks once', async () => {
    await storeUnowned('declined');
    const ask = vi.fn<AskIfOwn>(async () => false);
    await offerUnownedEdits('declined', 'me', ask);
    await offerUnownedEdits('declined', 'me', ask);

    expect(ask).toHaveBeenCalledOnce();
    expect(await findUnownedEdits('declined')).toHaveLength(1);
    expect(await ownEdits('declined')).toEqual([]);
  });

  it('asks each account that signs in on the page', async () => {
    await storeUnowned('switched');
    const ask = vi.fn<AskIfOwn>(async () => false);
    await offerUnownedEdits('switched', 'me', ask);
    await offerUnownedEdits('switched', 'them', ask);
    expect(ask).toHaveBeenCalledTimes(2);
  });

  it('gives them to the account on a yes', async () => {
    await storeUnowned('accepted');
    await offerUnownedEdits('accepted', 'me', async () => true);

    expect(await findUnownedEdits('accepted')).toEqual([]);
    expect(await ownEdits('accepted')).toHaveLength(1);
  });

  it('does not ask when there are none', async () => {
    const ask = vi.fn<AskIfOwn>(async () => true);
    await offerUnownedEdits('none', 'me', ask);
    expect(ask).not.toHaveBeenCalled();
  });
});
