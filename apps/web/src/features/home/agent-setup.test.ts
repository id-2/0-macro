import { describe, expect, it, vi } from 'vitest';
import {
  archiveType,
  MAX_CHAT_EXPORT_BYTES,
  pollAgentSetup,
  setupScreen,
} from './agent-setup';

describe('agent setup screens', () => {
  it('waits for real authorization, even after opening the run', () => {
    expect(setupScreen(undefined)).toBe('connect');
    expect(setupScreen({ state: 'waiting', nextStep: 'connect' })).toBe(
      'connect'
    );
    expect(setupScreen({ state: 'waiting', nextStep: 'prompt' })).toBe(
      'prompt'
    );
    expect(setupScreen({ state: 'active', nextStep: 'connections' })).toBe(
      'progress'
    );
    expect(setupScreen({ state: 'active', nextStep: null })).toBe('expired');
  });

  it('shows each terminal outcome instead of asking the user to connect again', () => {
    expect(setupScreen({ state: 'complete', nextStep: null })).toBe('complete');
    expect(setupScreen({ state: 'rolled_back', nextStep: null })).toBe(
      'rolled_back'
    );
  });
});

describe('chat export selection', () => {
  it('uses the archive extension, not the OS MIME guess', () => {
    expect(archiveType({ name: 'conversations.JSON', size: 123 })).toBe(
      'application/json'
    );
    expect(
      archiveType({ name: 'export.zip', size: MAX_CHAT_EXPORT_BYTES })
    ).toBe('application/zip');
    expect(archiveType({ name: 'data.json.exe', size: 123 })).toBeUndefined();
    expect(archiveType({ name: 'empty.zip', size: 0 })).toBeUndefined();
    expect(
      archiveType({ name: 'large.zip', size: MAX_CHAT_EXPORT_BYTES + 1 })
    ).toBeUndefined();
  });
});

describe('agent setup polling', () => {
  it('does not overlap slow reads, stops at a terminal result and aborts a closed window', async () => {
    vi.useFakeTimers();
    try {
      let finish!: (state: string) => void;
      const read = vi.fn((_: AbortSignal) => {
        const { promise, resolve } = Promise.withResolvers<string>();
        finish = resolve;
        return promise;
      });
      const receive = vi.fn((state: string) => state !== 'complete');
      const stop = pollAgentSetup(read, receive, vi.fn());
      await vi.advanceTimersByTimeAsync(6000);
      expect(read).toHaveBeenCalledTimes(1);
      finish('connected');
      await vi.advanceTimersByTimeAsync(2000);
      expect(receive).toHaveBeenCalledWith('connected');
      expect(read).toHaveBeenCalledTimes(2);
      finish('complete');
      await vi.advanceTimersByTimeAsync(4000);
      expect(read).toHaveBeenCalledTimes(2);
      stop();

      const close = pollAgentSetup(read, receive, vi.fn());
      const [signal] = read.mock.calls[2]!;
      close();
      expect(signal.aborted).toBe(true);
      finish('connected');
      await vi.advanceTimersByTimeAsync(4000);
      expect(receive).toHaveBeenCalledTimes(2);
      expect(read).toHaveBeenCalledTimes(3);
    } finally {
      vi.useRealTimers();
    }
  });
});
