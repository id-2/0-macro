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
  const read = readTestBundle({ testBundle }, 'rox.test-bundle', '1.0.0');
  await vi.runAllTimersAsync();
  expect(await read).toEqual(bundle);
  expect(testBundle).toHaveBeenCalledTimes(2);

  // Enabling it again asks the service, which may no longer serve it.
  await readTestBundle({ testBundle }, 'rox.test-bundle', '1.0.0');
  expect(testBundle).toHaveBeenCalledTimes(3);
});

it('does not repeat a read the service refused', async () => {
  const testBundle = vi
    .fn<ExtensionsClient['testBundle']>()
    .mockResolvedValue(err({ code: 'unknown_package', status: 404 }));
  await expect(
    readTestBundle({ testBundle }, 'rox.test-bundle', '2.0.0')
  ).rejects.toThrow('unknown_package');
  expect(testBundle).toHaveBeenCalledOnce();
});
