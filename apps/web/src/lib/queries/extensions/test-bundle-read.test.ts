import { err, ok } from 'neverthrow';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { ExtensionsClient } from './client';
import { readTestBundle } from './queries';

type Answer = Awaited<ReturnType<ExtensionsClient['testBundle']>>;
const bundle = {
  manifest: {},
  workerSource: 'source',
  workerSha256: 'digest',
} as Extract<Answer, { value: unknown }>['value'];

const open = new AbortController().signal;

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

it('reads the bundle again when the service could not be reached', async () => {
  const testBundle = vi
    .fn<ExtensionsClient['testBundle']>()
    .mockResolvedValueOnce(err({ code: 'unreachable' }))
    .mockResolvedValue(ok(bundle));
  const read = readTestBundle({ testBundle }, 'rox.test-bundle', '1.0.0', open);
  await vi.runAllTimersAsync();
  expect(await read).toEqual(bundle);
  expect(testBundle).toHaveBeenCalledTimes(2);

  // Enabling it again asks the service, which may no longer serve it.
  await readTestBundle({ testBundle }, 'rox.test-bundle', '1.0.0', open);
  expect(testBundle).toHaveBeenCalledTimes(3);
});

it('does not repeat a read the service refused', async () => {
  const testBundle = vi
    .fn<ExtensionsClient['testBundle']>()
    .mockResolvedValue(err({ code: 'unknown_package', status: 404 }));
  await expect(
    readTestBundle({ testBundle }, 'rox.test-bundle', '2.0.0', open)
  ).rejects.toThrow('unknown_package');
  expect(testBundle).toHaveBeenCalledOnce();
});

it('asks again when enabled during a retry of a read that was dropped', async () => {
  const testBundle = vi
    .fn<ExtensionsClient['testBundle']>()
    .mockResolvedValueOnce(err({ code: 'unreachable' }))
    .mockResolvedValue(ok(bundle));
  const disabled = new AbortController();
  const dropped = readTestBundle(
    { testBundle },
    'rox.test-bundle',
    '3.0.0',
    disabled.signal
  );
  const outcome = expect(dropped).rejects.toThrow();
  await vi.advanceTimersByTimeAsync(10);
  expect(testBundle).toHaveBeenCalledOnce();

  disabled.abort();
  const read = readTestBundle({ testBundle }, 'rox.test-bundle', '3.0.0', open);
  // No timer runs: the new read does not wait for the dropped one's retry.
  await vi.advanceTimersByTimeAsync(0);
  expect(await read).toEqual(bundle);
  await outcome;
  await vi.runAllTimersAsync();
  expect(testBundle).toHaveBeenCalledTimes(2);
});
