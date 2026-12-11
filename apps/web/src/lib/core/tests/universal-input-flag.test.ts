import { afterEach, expect, it, vi } from 'vitest';

const posthog = vi.hoisted(() => ({ isFeatureEnabled: vi.fn() }));
vi.mock('@app/lib/analytics', () => ({ analytics: { posthog } }));

afterEach(() => {
  vi.unstubAllEnvs();
  vi.resetModules();
  vi.clearAllMocks();
});

it.each([
  { mode: 'development', dev: false },
  { mode: 'local', dev: true },
  { mode: 'production', dev: true },
  { mode: 'production', dev: false },
])(
  'turns Universal Input on for $mode with DEV=$dev unless PostHog answers off',
  async ({ mode, dev }) => {
    vi.stubEnv('MODE', mode);
    vi.stubEnv('DEV', dev);
    vi.stubEnv('VITE_ENABLE_UNIVERSAL_INPUT', undefined);
    const { enableUniversalInput, isFeatureEnabled } = await import(
      '../constant/featureFlags'
    );
    expect(enableUniversalInput.override).toBeUndefined();
    expect(enableUniversalInput.fallback).toBe(true);
    for (const answer of [undefined, false, true]) {
      posthog.isFeatureEnabled.mockReturnValue(answer);
      expect(isFeatureEnabled(enableUniversalInput)).toBe(answer ?? true);
    }
    expect(posthog.isFeatureEnabled).toHaveBeenLastCalledWith(
      'enable-universal-input-v2'
    );
  }
);

it('ignores an explicit false on the old key and obeys one on the -v2 key', async () => {
  vi.stubEnv('MODE', 'production');
  vi.stubEnv('DEV', false);
  vi.stubEnv('VITE_ENABLE_UNIVERSAL_INPUT', undefined);
  const { enableUniversalInput, isFeatureEnabled } = await import(
    '../constant/featureFlags'
  );
  expect(enableUniversalInput.legacyKey).toBe('enable-universal-input');

  const answers = new Map<string, boolean>([['enable-universal-input', false]]);
  posthog.isFeatureEnabled.mockImplementation((key: string) =>
    answers.get(key)
  );
  expect(isFeatureEnabled(enableUniversalInput)).toBe(true);

  answers.set('enable-universal-input-v2', false);
  expect(isFeatureEnabled(enableUniversalInput)).toBe(false);
});

it.each([false, true])('honors the explicit override %s', async (enabled) => {
  vi.stubEnv('MODE', 'development');
  vi.stubEnv('DEV', true);
  vi.stubEnv('VITE_ENABLE_UNIVERSAL_INPUT', String(enabled));
  const { enableUniversalInput, isFeatureEnabled } = await import(
    '../constant/featureFlags'
  );
  expect(isFeatureEnabled(enableUniversalInput)).toBe(enabled);
  expect(posthog.isFeatureEnabled).not.toHaveBeenCalled();
});

it('keeps a switch off unless PostHog turns it on', async () => {
  vi.stubEnv('MODE', 'production');
  vi.stubEnv('DEV', false);
  vi.stubEnv('VITE_ENABLE_CHAT_SIDEBAR_SECTION_RESIZE', undefined);
  const { enableChatSidebarSectionResize, isFeatureEnabled } = await import(
    '../constant/featureFlags'
  );
  expect(enableChatSidebarSectionResize.override).toBeUndefined();
  expect(enableChatSidebarSectionResize.fallback).toBe(false);
  for (const answer of [undefined, false, true]) {
    posthog.isFeatureEnabled.mockReturnValue(answer);
    expect(isFeatureEnabled(enableChatSidebarSectionResize)).toBe(
      answer ?? false
    );
  }
  expect(posthog.isFeatureEnabled).toHaveBeenLastCalledWith(
    'enable-chat-sidebar-section-resize'
  );
});
