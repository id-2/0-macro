import { defineFlag, type RemoteFlag } from '@core/constant/featureFlags';
import { lazy } from '@core/util/lazy';
import { cleanup, render, screen } from '@solidjs/testing-library';
import { type JSX, Suspense } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

<<<<<<< HEAD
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
||||||| 969dd62ca1
const posthog = vi.hoisted(() => ({
  onFeatureFlags: vi.fn<PostHog['onFeatureFlags']>(),
  getFeatureFlagResult: vi.fn<PostHog['getFeatureFlagResult']>(),
  featureFlags: { getFlags: vi.fn<() => string[]>() },
  unsubscribe: vi.fn(),
  __loaded: true,
}));
=======
const channelTags: RemoteFlag = { key: 'enable-channel-tags' };
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b

// Pay the readers' cold module load once, at collection, not in the first test.
await import('./posthog');
vi.mock('@app/lib/analytics', () => ({ analytics: { posthog } }));

<<<<<<< HEAD
/** A switch: off until PostHog turns it on. */
const channelTags: RemoteFlag = {
  key: 'enable-channel-tags',
  override: undefined,
  fallback: false,
||||||| 969dd62ca1
const channelTags: RemoteFlag = {
  key: 'enable-channel-tags',
  override: undefined,
=======
/** The stack's flagPig: its flags, and whether it answers at all. */
const flagPig = {
  flags: new Map<string, boolean>(),
  reachable: true,
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
};

/** A product capability: on unless PostHog answers off. */
const productFlag: RemoteFlag = { ...channelTags, fallback: true };

async function fakeFlagPigFetch(url: string | URL | Request) {
  if (!flagPig.reachable) throw new TypeError('Failed to fetch');
  const path = new URL(String(url)).pathname;
  if (path === '/api/flags') {
    return Response.json({ flags: Object.fromEntries(flagPig.flags) });
  }
  return Response.json({ enabled: false }, { status: 404 });
}

/**
 * PostHog answers each listed key, and has no answer for any other. */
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

/** The app's flag readers as a local-stack build loads them: selected by
 * `VITE_FEATURE_FLAGS_SOURCE=flagpig`, with flagPig's host from SERVER_HOSTS.
 */
async function loadFlagReaders() {
  vi.resetModules();
  vi.stubEnv('VITE_LOCAL_SERVERS', 'flagpig');
  vi.stubEnv('VITE_FEATURE_FLAGS_SOURCE', 'flagpig');
  const readers = await import('./posthog');
  const { featureFlagSource } = await import('@app/lib/feature-flags/source');
  const { FLAGPIG_REFRESH_MS } = await import(
    '@app/lib/feature-flags/flagpig-source'
  );
  const { isFeatureEnabled } = await import('@core/constant/featureFlags');

  /** Resolves once flagPig's next answer has been applied. */
  const nextAnswer = () =>
    new Promise<void>((resolve) => {
      const unsubscribe = featureFlagSource().subscribe(() => {
        unsubscribe();
        resolve();
      });
    });

  return { ...readers, isFeatureEnabled, nextAnswer, FLAGPIG_REFRESH_MS };
}

async function renderFlag(opts: { enabledWhenUnreachable?: boolean } = {}) {
  const { useFeatureFlag, ShowFeatureFlag, ...rest } = await loadFlagReaders();
  const firstAnswer = rest.nextAnswer();
  let result!: ReturnType<typeof useFeatureFlag>;
  const mount = vi.fn();
  const Probe = () => {
    mount();
    result = useFeatureFlag(channelTags, opts);
    return (
      <ShowFeatureFlag flag={channelTags}>
        <button>New label</button>
      </ShowFeatureFlag>
    );
  };
  const view = render(() => <Probe />);
  return { result: () => result(), mount, firstAnswer, ...rest, ...view };
}

beforeEach(() => {
<<<<<<< HEAD
  vi.clearAllMocks();
  posthog.__loaded = true;
  posthog.getFeatureFlagResult.mockReset();
  posthog.featureFlags.ensureFlagsLoaded.mockReset();
  posthog.featureFlags.getFlags.mockReturnValue([]);
  posthog.onFeatureFlags.mockReturnValue(posthog.unsubscribe);
||||||| 969dd62ca1
  vi.clearAllMocks();
  posthog.getFeatureFlagResult.mockReset();
  posthog.featureFlags.getFlags.mockReturnValue([]);
  posthog.onFeatureFlags.mockReturnValue(posthog.unsubscribe);
  posthog.__loaded = true;
=======
  vi.useFakeTimers({ toFake: ['setInterval'] });
  vi.stubGlobal('fetch', fakeFlagPigFetch);
  localStorage.clear();
  flagPig.flags.clear();
  flagPig.reachable = true;
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
});
<<<<<<< HEAD
afterEach(cleanup);

describe('reactive PostHog flags', () => {
  it('hides an unknown switch and applies rollout changes without remounting', async () => {
    const view = renderFlag();
||||||| 969dd62ca1
afterEach(cleanup);

describe('reactive PostHog flags', () => {
  it('hides unknown flags and applies rollout changes without remounting', async () => {
    const view = renderFlag();
=======
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b

describe('flag readers over the local stack flagPig', () => {
  it('waits for flagPig, then shows a flip on the next poll without remounting', async () => {
    flagPig.flags.set(channelTags.key, false);
    const view = await renderFlag();
    expect(view.result()).toEqual({
      enabled: false,
      payload: undefined,
      loading: true,
    });

    await view.firstAnswer;
    expect(view.result().loading).toBe(false);
    expect(screen.queryByRole('button', { name: 'New label' })).toBeNull();

    flagPig.flags.set(channelTags.key, true);
    const flipped = view.nextAnswer();
    vi.advanceTimersByTime(view.FLAGPIG_REFRESH_MS);
    await flipped;
    expect(view.result().enabled).toBe(true);
    expect(view.isFeatureEnabled(channelTags)).toBe(true);
    expect(screen.getByRole('button', { name: 'New label' })).toBeTruthy();
    expect(view.mount).toHaveBeenCalledOnce();
  });

  it('asks flagPig again when the window regains focus', async () => {
    flagPig.flags.set(channelTags.key, false);
    const view = await renderFlag();
    await view.firstAnswer;

    flagPig.flags.set(channelTags.key, true);
    const flipped = view.nextAnswer();
    window.dispatchEvent(new Event('focus'));
    await flipped;
    expect(screen.getByRole('button', { name: 'New label' })).toBeTruthy();
  });

  it('keeps painted content while a flag-enabled lazy view loads', async () => {
    const { ShowFeatureFlag, nextAnswer } = await loadFlagReaders();
    let resolveView!: (view: { default: () => JSX.Element }) => void;
    let viewRequested!: () => void;
    const requested = new Promise<void>((r) => (viewRequested = r));
    const LazyView = lazy(
      () =>
        new Promise<{ default: () => JSX.Element }>((r) => {
          resolveView = r;
          viewRequested();
        })
    );
    flagPig.flags.set(channelTags.key, true);
    const firstAnswer = nextAnswer();
    render(() => (
      <Suspense fallback={<p>Suspense fallback</p>}>
        <ShowFeatureFlag flag={channelTags} fallback={<p>Painted</p>}>
          <LazyView />
        </ShowFeatureFlag>
      </Suspense>
    ));
    expect(screen.getByText('Painted')).toBeTruthy();

    // flagPig turned the flag on: the view loads behind the painted content.
    await requested;
    expect(screen.getByText('Painted')).toBeTruthy();
    expect(screen.queryByText('Suspense fallback')).toBeNull();

    resolveView({ default: () => <button>New label</button> });
    await firstAnswer;
    expect(
      await screen.findByRole('button', { name: 'New label' })
    ).toBeTruthy();
    expect(screen.queryByText('Painted')).toBeNull();
    expect(screen.queryByText('Suspense fallback')).toBeNull();
  });

  it('reads an unreachable flagPig as every flag off', async () => {
    flagPig.reachable = false;
    const view = await renderFlag();

<<<<<<< HEAD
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
||||||| 969dd62ca1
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

  it('treats an unreachable PostHog as flags-off by default', async () => {
    const view = renderFlag();

    await failToReachPostHog();
=======
    await view.firstAnswer;
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    expect(view.result()).toEqual({
      enabled: false,
      payload: undefined,
      loading: false,
    });
  });

<<<<<<< HEAD
  it('keeps a product flag on while PostHog loads and when it has no answer for the key', async () => {
    const view = renderFlag(productFlag);
||||||| 969dd62ca1
  // No API key, or the Vite dev server: PostHog never fetches, so a flag
  // that waited for its answer would stay loading for good.
  it('answers flags-off at once in a build that never started PostHog', () => {
    posthog.__loaded = false;
    const view = renderFlag();
=======
  it('lets a reader stay on while flagPig is unreachable, until it answers off', async () => {
    flagPig.reachable = false;
    const view = await renderFlag({ enabledWhenUnreachable: true });
    await view.firstAnswer;
    expect(view.result().enabled).toBe(true);
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b

<<<<<<< HEAD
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
||||||| 969dd62ca1
    expect(view.result()).toEqual({
      enabled: false,
      payload: 'fallback',
      loading: false,
    });
    expect(screen.queryByRole('button', { name: 'New label' })).toBeNull();
  });

  it('lets a reader stay on in a build that never started PostHog', () => {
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
=======
    flagPig.reachable = true;
    flagPig.flags.set(channelTags.key, false);
    const answered = view.nextAnswer();
    vi.advanceTimersByTime(view.FLAGPIG_REFRESH_MS);
    await answered;
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    expect(view.result().enabled).toBe(false);

    // The earlier "off" is still what flagPig last said.
    flagPig.reachable = false;
    const failed = view.nextAnswer();
    vi.advanceTimersByTime(view.FLAGPIG_REFRESH_MS);
    await failed;
    expect(view.result().enabled).toBe(false);
    expect(view.mount).toHaveBeenCalledOnce();
  });
<<<<<<< HEAD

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
||||||| 969dd62ca1

  it('does not turn a missing flag on when PostHog did answer', async () => {
    const view = renderFlag(channelTags, { enabledWhenUnreachable: true });

    await receiveFlags(undefined);
    expect(view.result()).toEqual({
      enabled: false,
      payload: 'fallback',
      loading: false,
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
=======
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
});
