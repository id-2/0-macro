import type { RemoteFlag } from '@core/constant/featureFlags';
import { lazy } from '@core/util/lazy';
import { cleanup, render, screen } from '@solidjs/testing-library';
import type { PostHog } from 'posthog-js';
import { type JSX, Suspense } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

type FeatureFlagsCallback = Parameters<PostHog['onFeatureFlags']>[0];

/** posthog-js as a deployed build has it: answers per key, and its flags callback. */
const posthog = vi.hoisted(() => ({
  // Set by `init`. False stands for a build without a PostHog project.
  __loaded: true,
  answers: new Map<string, boolean>(),
  callback: undefined as FeatureFlagsCallback | undefined,
  isFeatureEnabled: vi.fn((key: string) => posthog.answers.get(key)),
  getFeatureFlagPayload: () => undefined,
  onFeatureFlags: (next: FeatureFlagsCallback) => {
    posthog.callback = next;
    return () => {};
  },
  featureFlags: {
    getFlags: (): string[] => [],
    ensureFlagsLoaded: vi.fn<() => void>(),
  },
}));
vi.mock('./analytics-context', () => ({ useAnalytics: () => ({ posthog }) }));
vi.mock('@app/lib/analytics', () => ({ analytics: { posthog } }));

/** A switch: off until the source turns it on. */
const channelTags: RemoteFlag = { key: 'enable-channel-tags', fallback: false };

/** A product capability: on unless the source answers off. */
const productFlag: RemoteFlag = { ...channelTags, fallback: true };

// Pay the readers' cold module load once, at collection, not in the first test.
await import('./posthog');

/** The stack's flagPig: its flags, and whether it answers at all. */
const flagPig = {
  flags: new Map<string, boolean>(),
  reachable: true,
};

async function fakeFlagPigFetch(url: string | URL | Request) {
  if (!flagPig.reachable) throw new TypeError('Failed to fetch');
  const path = new URL(String(url)).pathname;
  if (path === '/api/flags') {
    return Response.json({ flags: Object.fromEntries(flagPig.flags) });
  }
  return Response.json({ enabled: false }, { status: 404 });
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

async function renderFlag(
  opts: { enabledWhenUnreachable?: boolean } = {},
  flag = channelTags
) {
  const { useFeatureFlag, ShowFeatureFlag, ...rest } = await loadFlagReaders();
  const firstAnswer = rest.nextAnswer();
  let result!: ReturnType<typeof useFeatureFlag>;
  const mount = vi.fn();
  const Probe = () => {
    mount();
    result = useFeatureFlag(flag, opts);
    return (
      <ShowFeatureFlag flag={flag}>
        <button>New label</button>
      </ShowFeatureFlag>
    );
  };
  const view = render(() => <Probe />);
  return { result: () => result(), mount, firstAnswer, ...rest, ...view };
}

beforeEach(() => {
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
});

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

  it('reads an unreachable flagPig as every switch off', async () => {
    flagPig.reachable = false;
    const view = await renderFlag();

    await view.firstAnswer;
    expect(view.result()).toEqual({
      enabled: false,
      payload: undefined,
      loading: false,
    });
  });

  it('lets a reader stay on while flagPig is unreachable, until it answers off', async () => {
    flagPig.reachable = false;
    const view = await renderFlag({ enabledWhenUnreachable: true });
    await view.firstAnswer;
    expect(view.result().enabled).toBe(true);

    flagPig.reachable = true;
    flagPig.flags.set(channelTags.key, false);
    const answered = view.nextAnswer();
    vi.advanceTimersByTime(view.FLAGPIG_REFRESH_MS);
    await answered;
    expect(view.result().enabled).toBe(false);

    // The earlier "off" is still what flagPig last said.
    flagPig.reachable = false;
    const failed = view.nextAnswer();
    vi.advanceTimersByTime(view.FLAGPIG_REFRESH_MS);
    await failed;
    expect(view.result().enabled).toBe(false);
    expect(view.mount).toHaveBeenCalledOnce();
  });

  it('keeps a product capability on while flagPig loads and when it is unreachable', async () => {
    flagPig.reachable = false;
    const view = await renderFlag({}, productFlag);
    expect(view.result()).toMatchObject({ enabled: true, loading: true });

    await view.firstAnswer;
    expect(view.result()).toMatchObject({ enabled: true, loading: false });
  });
});

/** The app's flag readers as a deployed build loads them, over PostHog. */
async function renderPostHogFlag(
  pick: (
    flags: typeof import('@core/constant/featureFlags')
  ) => RemoteFlag = () => channelTags,
  opts: { enabledWhenUnreachable?: boolean } = {}
) {
  vi.resetModules();
  vi.stubEnv('VITE_FEATURE_FLAGS_SOURCE', 'posthog');
  const { PosthogProvider, ShowFeatureFlag, useFeatureFlag } = await import(
    './posthog'
  );
  const registry = await import('@core/constant/featureFlags');
  const flag = pick(registry);
  let result!: ReturnType<typeof useFeatureFlag<string>>;
  const Probe = () => {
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
  render(() => (
    <PosthogProvider>
      <Probe />
    </PosthogProvider>
  ));
  return {
    result: () => result(),
    imperative: () => registry.isFeatureEnabled(flag),
    shown: () => screen.queryByRole('button', { name: 'New label' }) !== null,
  };
}

/** PostHog answers each listed key, and has no answer for any other. */
async function postHogAnswers(answers: Record<string, boolean>) {
  posthog.answers = new Map(Object.entries(answers));
  posthog.callback?.([], answers);
  await new Promise((resolve) => setTimeout(resolve));
}

/** The flag request got no answer: blocked, offline, or PostHog is down. */
async function failToReachPostHog() {
  posthog.callback?.([], {}, { errorsLoading: true });
  await new Promise((resolve) => setTimeout(resolve));
}

describe('flag readers over PostHog', () => {
  beforeEach(() => {
    posthog.__loaded = true;
    posthog.answers = new Map();
    posthog.callback = undefined;
    posthog.isFeatureEnabled.mockClear();
    posthog.featureFlags.ensureFlagsLoaded.mockReset();
  });

  it('keeps a product capability on while PostHog loads and when it has no answer for the key', async () => {
    const view = await renderPostHogFlag(() => productFlag);
    expect(view.result()).toEqual({
      enabled: true,
      payload: 'fallback',
      loading: true,
    });
    expect(view.shown()).toBe(true);

    await postHogAnswers({});
    expect(view.result()).toEqual({
      enabled: true,
      payload: 'fallback',
      loading: false,
    });
    expect(view.imperative()).toBe(true);
    expect(view.shown()).toBe(true);
  });

  it('keeps a product capability on when PostHog is unreachable, unless it last answered off', async () => {
    const view = await renderPostHogFlag(() => productFlag);
    await failToReachPostHog();
    expect(view.result()).toMatchObject({ enabled: true, loading: false });

    await postHogAnswers({ [productFlag.key]: false });
    expect(view.result().enabled).toBe(false);
    expect(view.shown()).toBe(false);

    // The earlier "off" is still what PostHog last said.
    await failToReachPostHog();
    expect(view.result().enabled).toBe(false);
  });

  it('leaves a switch off when PostHog is unreachable or has no answer for it', async () => {
    const view = await renderPostHogFlag();
    await failToReachPostHog();
    expect(view.result()).toMatchObject({ enabled: false, loading: false });

    await postHogAnswers({});
    expect(view.result()).toMatchObject({ enabled: false, loading: false });
  });

  it('does not turn a missing switch on when PostHog did answer', async () => {
    const view = await renderPostHogFlag(() => channelTags, {
      enabledWhenUnreachable: true,
    });
    await postHogAnswers({});
    expect(view.result()).toMatchObject({ enabled: false, loading: false });
  });

  it('stops loading when the PostHog project has no flags', async () => {
    // PostHog sends no flag request for such a project, so it reports flags
    // only when asked to load them.
    posthog.featureFlags.ensureFlagsLoaded.mockImplementation(() => {
      queueMicrotask(() => posthog.callback?.([], {}));
    });
    const view = await renderPostHogFlag(() => productFlag);
    await new Promise((resolve) => setTimeout(resolve));
    expect(posthog.featureFlags.ensureFlagsLoaded).toHaveBeenCalledOnce();
    expect(view.result()).toMatchObject({ enabled: true, loading: false });
  });

  it.each([
    { name: 'a switch', flag: channelTags, enabled: false },
    { name: 'a product capability', flag: productFlag, enabled: true },
  ])(
    'settles $name on its fallback at once when the build has no PostHog',
    async ({ flag, enabled }) => {
      posthog.__loaded = false;
      const view = await renderPostHogFlag(() => flag);
      expect(view.result()).toEqual({
        enabled,
        payload: 'fallback',
        loading: false,
      });
      expect(posthog.featureFlags.ensureFlagsLoaded).not.toHaveBeenCalled();
    }
  );

  it('lets a reader stay on when the build has no PostHog', async () => {
    posthog.__loaded = false;
    const view = await renderPostHogFlag(() => channelTags, {
      enabledWhenUnreachable: true,
    });
    expect(view.result()).toMatchObject({ enabled: true, loading: false });
  });

  // Definitions as the registry makes them: a product capability reads
  // `<key>-v2`, a switch reads its key unchanged.
  it('ignores the old key of a product capability and turns it off by <key>-v2', async () => {
    const view = await renderPostHogFlag(({ defineFlag }) =>
      defineFlag({ key: 'enable-gantt' })
    );
    await postHogAnswers({ 'enable-gantt': false });
    expect(view.result().enabled).toBe(true);
    expect(view.imperative()).toBe(true);
    expect(posthog.isFeatureEnabled).not.toHaveBeenCalledWith('enable-gantt');

    await postHogAnswers({ 'enable-gantt': true, 'enable-gantt-v2': false });
    expect(view.result().enabled).toBe(false);
    expect(view.imperative()).toBe(false);
    expect(view.shown()).toBe(false);
  });

  it('keeps a switch on its unchanged key', async () => {
    const view = await renderPostHogFlag(({ defineFlag }) =>
      defineFlag({ key: 'enable-gantt', kind: 'variant' })
    );
    await postHogAnswers({ 'enable-gantt': true });
    expect(view.result().enabled).toBe(true);

    await postHogAnswers({ 'enable-gantt': false, 'enable-gantt-v2': true });
    expect(view.result().enabled).toBe(false);
    expect(posthog.isFeatureEnabled).not.toHaveBeenCalledWith(
      'enable-gantt-v2'
    );
  });
});
