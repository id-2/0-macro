import type { WritableDocumentFile } from '@rox-one/extension-sdk';
import { describe, expect, it, vi } from 'vitest';
import { reportingText } from './reporting-text';

const encode = (text: string) => new TextEncoder().encode(text);

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: Error) => void;
  const promise = new Promise<T>((onResolve, onReject) => {
    resolve = onResolve;
    reject = onReject;
  });
  return { promise, resolve, reject };
}

type Stored = Awaited<ReturnType<WritableDocumentFile['read']>>;

const stored = (text: string, version = 7): Stored => ({
  bytes: encode(text).buffer as ArrayBuffer,
  version,
});

function setup(file: Partial<WritableDocumentFile> = {}) {
  const block = { text: 'opened' };
  const reporting = reportingText(
    {
      read: async () => stored('stored'),
      write: async () => ({ saved: 8 }),
      ...file,
    },
    {
      get: () => block.text,
      set: (text) => {
        block.text = text;
      },
    }
  );
  return { ...reporting, block };
}

describe('reportingText', () => {
  it('applies the text a read returned', async () => {
    const { file, block } = setup();
    expect((await file.read()).version).toBe(7);
    expect(block.text).toBe('stored');
  });

  it('applies the text a write stored', async () => {
    const write = vi.fn(async () => ({ saved: 8 }));
    const { file, block } = setup({ write });
    expect(await file.write(encode('new'), 7)).toEqual({ saved: 8 });
    expect(write).toHaveBeenCalledWith(encode('new'), 7);
    expect(block.text).toBe('new');
  });

  it('applies nothing when the write is refused or fails', async () => {
    const refused = setup({ write: async () => ({ conflict: 9 }) });
    expect(await refused.file.write(encode('new'), 7)).toEqual({ conflict: 9 });
    expect(refused.block.text).toBe('opened');

    const failed = setup({
      write: async () => {
        throw new Error('offline');
      },
    });
    await expect(failed.file.write(encode('new'), 7)).rejects.toThrow(
      'offline'
    );
    expect(failed.block.text).toBe('opened');
  });

  it('keeps text typed while a read or a write was on its way', async () => {
    const reading = deferred<Stored>();
    const read = setup({ read: () => reading.promise });
    const readDone = read.file.read();
    await Promise.resolve();
    read.block.text = 'typed';
    reading.resolve(stored('stored'));
    await readDone;
    expect(read.block.text).toBe('typed');

    const writing = deferred<{ saved: number }>();
    const write = setup({ write: () => writing.promise });
    const writeDone = write.file.write(encode('new'), 7);
    write.block.text = 'typed';
    writing.resolve({ saved: 8 });
    await writeDone;
    expect(write.block.text).toBe('typed');
  });

  it('applies overlapping provider writes in the order they are stored', async () => {
    const first = deferred<{ saved: number }>();
    const second = deferred<{ saved: number }>();
    const queue = [first, second];
    const { file, block } = setup({ write: () => queue.shift()!.promise });
    const done = [file.write(encode('one'), 7), file.write(encode('two'), 8)];
    first.resolve({ saved: 8 });
    await done[0];
    second.resolve({ saved: 9 });
    await done[1];
    expect(block.text).toBe('two');
  });

  it('reads after the saves the built-in editor still has open', async () => {
    const saves = [deferred<void>(), deferred<void>()];
    const read = vi.fn(async () => stored('typed more'));
    const { file, save, block } = setup({ read });
    block.text = 'typed more';
    const editor = async () => {
      await save(() => saves[0].promise);
      await save(() => saves[1].promise);
    };
    const saved = editor();
    const reading = file.read();
    saves[0].resolve();
    await new Promise((resolve) => setTimeout(resolve));
    expect(read).not.toHaveBeenCalled();
    saves[1].resolve();
    await Promise.all([saved, reading]);
    expect(read).toHaveBeenCalledOnce();
    expect(block.text).toBe('typed more');
  });

  it('keeps typed text whose save failed', async () => {
    const { file, save, block } = setup();
    block.text = 'typed';
    const saving = save(() => Promise.reject(new Error('offline')));
    const reading = file.read();
    await expect(saving).rejects.toThrow('offline');
    await reading;
    expect(block.text).toBe('typed');
  });
});
