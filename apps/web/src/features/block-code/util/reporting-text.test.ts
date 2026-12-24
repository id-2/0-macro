import type { WritableDocumentFile } from '@rox-one/extension-sdk';
import { describe, expect, it, vi } from 'vitest';
import { reportingText } from './reporting-text';

const bytes = (text: string) => new TextEncoder().encode(text);

function setup(write: WritableDocumentFile['write']) {
  const onText = vi.fn();
  const file = reportingText(
    {
      read: async () => ({
        bytes: bytes('stored').buffer as ArrayBuffer,
        version: 7,
      }),
      write,
    },
    onText
  );
  return { file, onText };
}

describe('reportingText', () => {
  it('reports the text a read returned', async () => {
    const { file, onText } = setup(vi.fn());
    expect((await file.read()).version).toBe(7);
    expect(onText.mock.calls).toEqual([['stored']]);
  });

  it('reports the text a write stored', async () => {
    const write = vi.fn(async () => ({ saved: 8 }));
    const { file, onText } = setup(write);
    expect(await file.write(bytes('new'), 7)).toEqual({ saved: 8 });
    expect(write).toHaveBeenCalledWith(bytes('new'), 7);
    expect(onText.mock.calls).toEqual([['new']]);
  });

  it('reports nothing when the write is refused or fails', async () => {
    const refused = setup(async () => ({ conflict: 9 }));
    expect(await refused.file.write(bytes('new'), 7)).toEqual({ conflict: 9 });
    expect(refused.onText).not.toHaveBeenCalled();

    const failed = setup(async () => {
      throw new Error('offline');
    });
    await expect(failed.file.write(bytes('new'), 7)).rejects.toThrow('offline');
    expect(failed.onText).not.toHaveBeenCalled();
  });
});
