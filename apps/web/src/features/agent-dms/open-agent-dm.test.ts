import { createRoot } from 'solid-js';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useOpenAgentDm } from './open-agent-dm';

const mocks = vi.hoisted(() => ({
  session: 0,
  mutate: vi.fn(),
  replace: vi.fn(),
  close: vi.fn(),
  failed: vi.fn(),
  fallback: vi.fn(),
}));

vi.mock('@app/lib/i18n', () => ({ t: (key: string) => key }));
vi.mock('@core/mobile/isMobile', () => ({ isMobile: () => true }));
vi.mock('@core/component/Toast/Toast', () => ({
  toast: { failure: mocks.failed },
}));
vi.mock('@components/app/split-layout/layout', () => ({
  useSplitLayout: () => ({ replaceSplit: mocks.replace }),
}));
vi.mock('@core/constant/SettingsState', () => ({
  useSettingsState: () => ({ closeSettings: mocks.close }),
}));
vi.mock('@queries/auth/account-scope', () => ({
  currentQueryAccount: () => ({ session: mocks.session }),
  isCurrentQueryAccount: (account: { session: number }) =>
    account.session === mocks.session,
}));
vi.mock('@queries/channel/get-or-create-dm', () => ({
  useGetOrCreateDirectMessageMutation: () => ({ mutateAsync: mocks.mutate }),
}));

function setup() {
  return createRoot((dispose) => ({
    dispose,
    open: useOpenAgentDm(mocks.fallback).open,
  }));
}

describe('opening a persona chat', () => {
  beforeEach(() => vi.clearAllMocks());

  it('falls back to the existing profile on failure without requesting another bot', async () => {
    const { open, dispose } = setup();
    mocks.mutate.mockRejectedValueOnce(new Error('offline'));
    await open('bot');
    expect(mocks.mutate).toHaveBeenCalledExactlyOnceWith({
      recipient_id: 'bot|bot',
    });
    expect(mocks.fallback).toHaveBeenCalledExactlyOnceWith('bot');
    expect(mocks.replace).not.toHaveBeenCalled();
    dispose();
  });

  it.each(['success', 'error'])(
    'ignores a late %s after a new sign-in',
    async (result) => {
      const { open, dispose } = setup();
      if (result === 'success')
        mocks.mutate.mockResolvedValueOnce({ channel_id: 'previous' });
      else mocks.mutate.mockRejectedValueOnce(new Error('offline'));
      const pending = open('a');
      mocks.session++;
      await pending;
      expect(mocks.replace).not.toHaveBeenCalled();
      expect(mocks.close).not.toHaveBeenCalled();
      expect(mocks.failed).not.toHaveBeenCalled();
      expect(mocks.fallback).not.toHaveBeenCalled();
      dispose();
    }
  );

  it('only navigates to the last requested DM while the view is mounted', async () => {
    const { open, dispose } = setup();
    mocks.mutate
      .mockResolvedValueOnce({ channel_id: 'old' })
      .mockResolvedValueOnce({ channel_id: 'new' })
      .mockResolvedValueOnce({ channel_id: 'late' });
    await Promise.all([open('a'), open('b')]);
    const late = open('c');
    dispose();
    await late;
    expect(mocks.replace).toHaveBeenCalledExactlyOnceWith({
      content: { type: 'channel', id: 'new' },
    });
    expect(mocks.close).toHaveBeenCalledTimes(1);
  });
});
