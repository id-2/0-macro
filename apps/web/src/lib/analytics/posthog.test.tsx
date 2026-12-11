import { defineFlag, type RemoteFlag } from '@core/constant/featureFlags';
import { lazy } from '@core/util/lazy';
import { cleanup, render, screen } from '@solidjs/testing-library';
import type { FeatureFlagResult, PostHog } from 'posthog-js';
import { type JSX, Suspense } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PosthogProvider, ShowFeatureFlag, useFeatureFlag } from './posthog';

const posthog = vi.hoisted(() => ({
  // Set by `init`. False stands for a build without a PostHog project.
  __loaded: true,
  onFeatureFlags: vi.fn<PostHog['onFeatureFlags']>(),
  getFeatureFlagResult: vi.fn<PostHog['getFeatureFlagResult']>(),
  featureFlags: {
    getFlags: vi.fn<() => string[]>(),
    ensureFlagsLoaded: vi.fn<() => void>(),
  },
  unsubscribe: vi.fn(),
}));

vi.mock('./analytics-context', () => ({
  useAnalytics: () => ({ posthog }),
}));
vi.mock('@app/lib/analytics', () => ({ analytics: { posthog } }));

/** A switch: off until PostHog turns it on. */
const channelTags: RemoteFlag = {
  key: 'enable-channel-tags',
  override: undefined,
  fallback: false,
};

/** A product capability: on unless PostHog answers off. */
const productFlag: RemoteFlag = { ...channelTags, fallback: true };

async function receiveFlags(
  result: FeatureFlagResult | undefined,
  flags = result?.enabled ? [channelTags.key] : []
) {
  posthog.getFeatureFlagResult.mockReturnValue(result);
  const callback = posthog.onFeatureFlags.mock.calls[0]?.[0];
  if (!callback) throw new Error('PostHog provider is not mounted');
  callback(flags, result ? { [result.key]: result.enabled } : {});
  await new Promise((resolve) => setTimeout(resolve));
}

/** PostHog answers each listed key, and has no answer for any other. */
async function receiveAnswers(answers: Record<string, boolean>) {
  posthog.getFeatureFlagResult.mockImplementation((key: string) =>
    key in answers
      ? {
          key,
          enabled: answers[key] ?? false,
          variant: undefined,
          payload: undefined,
        }
      : undefined
  );
  const callback = posthog.onFeatureFlags.mock.calls[0]?.[0];
  if (!callback) throw new Error('PostHog provider is not mounted');
  callback(
    Object.keys(answers).filter((key) => answers[key]),
    answers
  );
  await new Promise((resolve) => setTimeout(resolve));
}

/** The flag request got no answer: blocked, offline, or PostHog is down. */
async function failToReachPostHog(cached?: FeatureFlagResult) {
  posthog.getFeatureFlagResult.mockReturnValue(cached);
  const callback = posthog.onFeatureFlags.mock.calls[0]?.[0];
  if (!callback) throw new Error('PostHog provider is not mounted');
  callback([], {}, { errorsLoading: true });
  await new Promise((resolve) => setTimeout(resolve));
}

function flagResult(enabled: boolean, payload?: string): FeatureFlagResult {
  return { key: channelTags.key, enabled, variant: undefined, payload };
}

function renderFlag(
  flag: RemoteFlag = channelTags,
  opts: { enabledWhenUnreachable?: boolean } = {}
) {
  let result!: ReturnType<typeof useFeatureFlag<string>>;
  const mount = vi.fn();
  const Probe = () => {
    mount();
    result = useFeatureFlag<string>(flag, {
      fallbackPayload: 'fallback',
      ...opts,
    });
    return (
      <ShowFeatureFlag flag={flag}>
        <button>New label</button>
      </ShowFeatureFlag>
    );
  };
  const view = render(() => (
    <PosthogProvider>
      <Probe />
    </PosthogProvider>
  ));
  return { result, mount, ...view };
}

beforeEach(() => {
  vi.clearAllMocks();
  posthog.__loaded = true;
  posthog.getFeatureFlagResult.mockReset();
  posthog.featureFlags.ensureFlagsLoaded.mockReset();
  posthog.featureFlags.getFlags.mockReturnValue([]);
  posthog.onFeatureFlags.mockReturnValue(posthog.unsubscribe);
});
afterEach(cleanup);

describe('reactive PostHog flags', () => {
  it('hides an unknown switch and applies rollout changes without remounting', async () => {
    const view = renderFlag();

    expect(view.result()).toEqual({
      enabled: false,
      payload: 'fallback',
      loading: true,
    });
    expect(screen.queryByRole('button', { name: 'New label' })).toBeNull();

    await receiveFlags(undefined);
    expect(view.result().loading).toBe(false);
    expect(screen.queryByRole('button', { name: 'New label' })).toBeNull();

    await receiveFlags(flagResult(true));
    expect(view.result().enabled).toBe(true);
    expect(screen.getByRole('button', { name: 'New label' })).toBeTruthy();

    await receiveFlags(flagResult(false));
    expect(view.result().enabled).toBe(false);
    expect(screen.queryByRole('button', { name: 'New label' })).toBeNull();
    expect(view.mount).toHaveBeenCalledOnce();

    view.unmount();
    expect(posthog.unsubscribe).toHaveBeenCalledOnce();
  });

  it('refreshes payloads when the enabled flag list is unchanged', async () => {
    const view = renderFlag();
    const flags = [channelTags.key];

    await receiveFlags(flagResult(true, 'first'), flags);
    expect(view.result().payload).toBe('first');

    await receiveFlags(flagResult(true, 'second'), flags);
    expect(view.result().payload).toBe('second');
    expect(view.mount).toHaveBeenCalledOnce();
  });

  it('keeps painted content while a flag-enabled lazy view loads', async () => {
    let resolveView!: (view: { default: () => JSX.Element }) => void;
    const LazyView = lazy(
      () =>
        new Promise<{ default: () => JSX.Element }>((r) => (resolveView = r))
    );
    render(() => (
      <PosthogProvider>
        <Suspense fallback={<p>Suspense fallback</p>}>
          <ShowFeatureFlag flag={channelTags} fallback={<p>Painted</p>}>
            <LazyView />
          </ShowFeatureFlag>
        </Suspense>
      </PosthogProvider>
    ));
    expect(screen.getByText('Painted')).toBeTruthy();

    await receiveFlags(flagResult(true));
    expect(screen.queryByText('Suspense fallback')).toBeNull();
    expect(screen.getByText('Painted')).toBeTruthy();

    resolveView({ default: () => <button>New label</button> });
    expect(
      await screen.findByRole('button', { name: 'New label' })
    ).toBeTruthy();
    expect(screen.queryByText('Painted')).toBeNull();
    expect(screen.queryByText('Suspense fallback')).toBeNull();
  });

  it('serves cached flags before PostHog answers, then applies the answer', async () => {
    posthog.featureFlags.getFlags.mockReturnValue([channelTags.key]);
    posthog.getFeatureFlagResult.mockReturnValue(flagResult(true, 'cached'));
    const view = renderFlag();

    expect(view.result()).toEqual({
      enabled: true,
      payload: 'cached',
      loading: false,
    });
    expect(screen.getByRole('button', { name: 'New label' })).toBeTruthy();

    await receiveFlags(flagResult(false));
    expect(view.result().enabled).toBe(false);
    expect(screen.queryByRole('button', { name: 'New label' })).toBeNull();
    expect(view.mount).toHaveBeenCalledOnce();
  });

  it('leaves a switch off when PostHog is unreachable', async () => {
    const view = renderFlag();

    await failToReachPostHog();
    expect(view.result()).toEqual({
      enabled: false,
      payload: 'fallback',
      loading: false,
    });
  });

  it('keeps a product flag on while PostHog loads and when it has no answer for the key', async () => {
    const view = renderFlag(productFlag);

    expect(view.result()).toEqual({
      enabled: true,
      payload: 'fallback',
      loading: true,
    });
    expect(screen.getByRole('button', { name: 'New label' })).toBeTruthy();

    await receiveFlags(undefined);
    expect(view.result()).toEqual({
      enabled: true,
      payload: 'fallback',
      loading: false,
    });
    expect(screen.getByRole('button', { name: 'New label' })).toBeTruthy();
    expect(view.mount).toHaveBeenCalledOnce();
  });

  it('stops loading when the PostHog project has no flags', async () => {
    // PostHog sends no flag request for such a project, so it reports flags
    // only when asked to load them.
    posthog.featureFlags.ensureFlagsLoaded.mockImplementation(() => {
      queueMicrotask(() => posthog.onFeatureFlags.mock.calls[0]?.[0]([], {}));
    });
    const view = renderFlag(productFlag);

    expect(view.result().loading).toBe(true);

    await new Promise((resolve) => setTimeout(resolve));
    expect(view.result()).toEqual({
      enabled: true,
      payload: 'fallback',
      loading: false,
    });
  });

  it('turns a product flag off when PostHog answers off, and on again', async () => {
    const view = renderFlag(productFlag);

    await receiveFlags(flagResult(false));
    expect(view.result().enabled).toBe(false);
    expect(screen.queryByRole('button', { name: 'New label' })).toBeNull();

    await receiveFlags(flagResult(true));
    expect(view.result().enabled).toBe(true);
    expect(screen.getByRole('button', { name: 'New label' })).toBeTruthy();
    expect(view.mount).toHaveBeenCalledOnce();
  });

  it('keeps a product flag on when PostHog is unreachable, unless it last answered off', async () => {
    const view = renderFlag(productFlag);

    await failToReachPostHog();
    expect(view.result()).toEqual({
      enabled: true,
      payload: 'fallback',
      loading: false,
    });

    await receiveFlags(flagResult(false));
    expect(view.result().enabled).toBe(false);

    // The earlier "off" is still what PostHog last said.
    await failToReachPostHog(flagResult(false));
    expect(view.result().enabled).toBe(false);
  });

  it.each([
    { name: 'a switch', flag: channelTags, enabled: false },
    { name: 'a product flag', flag: productFlag, enabled: true },
  ])(
    'settles $name on its fallback at once when the build has no PostHog',
    ({ flag, enabled }) => {
      posthog.__loaded = false;
      const view = renderFlag(flag);

      expect(view.result()).toEqual({
        enabled,
        payload: 'fallback',
        loading: false,
      });
      expect(posthog.getFeatureFlagResult).not.toHaveBeenCalled();
      expect(posthog.featureFlags.ensureFlagsLoaded).not.toHaveBeenCalled();
    }
  );

  it('lets a reader stay on when the build has no PostHog', () => {
    posthog.__loaded = false;
    const view = renderFlag(channelTags, { enabledWhenUnreachable: true });

    expect(view.result()).toEqual({
      enabled: true,
      payload: 'fallback',
      loading: false,
    });
  });

  it('lets a reader stay on while PostHog is unreachable, until it answers off', async () => {
    const view = renderFlag(channelTags, { enabledWhenUnreachable: true });
    expect(view.result().enabled).toBe(false);

    await failToReachPostHog();
    expect(view.result()).toEqual({
      enabled: true,
      payload: 'fallback',
      loading: false,
    });

    await receiveFlags(flagResult(false));
    expect(view.result().enabled).toBe(false);

    // The earlier "off" is still what PostHog last said.
    await failToReachPostHog(flagResult(false));
    expect(view.result().enabled).toBe(false);
    expect(view.mount).toHaveBeenCalledOnce();
  });

  it('does not turn a missing flag on when PostHog did answer', async () => {
    const view = renderFlag(channelTags, { enabledWhenUnreachable: true });

    await receiveFlags(undefined);
    expect(view.result()).toEqual({
      enabled: false,
      payload: 'fallback',
      loading: false,
    });
  });

  describe('flag semantics v2', () => {
    // Real registry definitions: a product capability reads `<key>-v2`, a
    // switch reads its key unchanged.
    const product = defineFlag({ key: 'enable-test-capability' });
    const toggle = defineFlag({ key: 'enable-test-switch', kind: 'variant' });

    it('ignores an explicit false on the old key of a product capability', async () => {
      const view = renderFlag(product);

      await receiveAnswers({ 'enable-test-capability': false });
      expect(view.result()).toEqual({
        enabled: true,
        payload: 'fallback',
        loading: false,
      });
      expect(screen.getByRole('button', { name: 'New label' })).toBeTruthy();
      expect(posthog.getFeatureFlagResult).toHaveBeenCalledWith(
        'enable-test-capability-v2'
      );
      expect(posthog.getFeatureFlagResult).not.toHaveBeenCalledWith(
        'enable-test-capability'
      );
    });

    it('turns a product capability off on an explicit false for <key>-v2', async () => {
      const view = renderFlag(product);

      await receiveAnswers({
        'enable-test-capability': true,
        'enable-test-capability-v2': false,
      });
      expect(view.result().enabled).toBe(false);
      expect(screen.queryByRole('button', { name: 'New label' })).toBeNull();

      await receiveAnswers({ 'enable-test-capability-v2': true });
      expect(view.result().enabled).toBe(true);
      expect(view.mount).toHaveBeenCalledOnce();
    });

    it('keeps a switch on its unchanged key, true and false', async () => {
      const view = renderFlag(toggle);

      await receiveAnswers({ 'enable-test-switch': true });
      expect(view.result().enabled).toBe(true);
      expect(screen.getByRole('button', { name: 'New label' })).toBeTruthy();

      await receiveAnswers({ 'enable-test-switch': false });
      expect(view.result().enabled).toBe(false);

      // A -v2 answer means nothing to a switch.
      await receiveAnswers({ 'enable-test-switch-v2': true });
      expect(view.result().enabled).toBe(false);
      expect(posthog.getFeatureFlagResult).not.toHaveBeenCalledWith(
        'enable-test-switch-v2'
      );
    });
  });

  it.each([false, true])(
    'keeps the explicit %s override authoritative',
    async (override) => {
      const view = renderFlag({ ...channelTags, override });

      expect(view.result()).toEqual({
        enabled: override,
        payload: 'fallback',
        loading: false,
      });

      await receiveFlags(flagResult(!override, 'remote'));
      expect(view.result()).toEqual({
        enabled: override,
        payload: 'fallback',
        loading: false,
      });
      expect(posthog.getFeatureFlagResult).not.toHaveBeenCalled();
    }
  );
});
