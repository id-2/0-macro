import { useAnalytics } from '@app/lib/analytics/analytics-context';
import { featureFlagSource } from '@app/lib/feature-flags/source';
import type { RemoteFlag } from '@core/constant/featureFlags';
import { createAssertedContextProvider } from '@core/context/createContext';
import type { JsonType } from 'posthog-js';
import { type Accessor, createMemo, type JSX, Show } from 'solid-js';

export const [PosthogProvider, usePosthog, useOptionalPosthog] =
  createAssertedContextProvider('PosthogProvider', () => {
    const analytics = useAnalytics();
<<<<<<< HEAD

    // `init` never ran: this build has no PostHog project, or analytics is off
    // (the dev server). No answer will ever arrive, so nothing waits for one
    // and every flag settles on its fallback.
    const connected = analytics.posthog.__loaded === true;

    // PostHog only reports flags once `/flags` answers, but it already serves
    // the flags it cached on the previous visit. Starting from that cache means
    // returning users paint flagged UI once, not flags-off first and then again
    // when the answer lands (e.g. soup lists reloading on a transport swap).
    const cachedFlags = analytics.posthog.featureFlags?.getFlags() ?? [];
    const [featureFlags, setFeatureFlags] = createSignal<string[]>(
      cachedFlags,
      { equals: false }
    );
    // Distinguishes "flags not fetched yet" from "no flags enabled": both
    // leave featureFlags empty, but destructive flag-off fallbacks (e.g.
    // RedirectSplit) must not fire before the answer arrives. Set even on
    // errorsLoading so a PostHog outage degrades to each flag's fallback, not
    // a hang.
    const [flagsLoaded, setFlagsLoaded] = createSignal(
      !connected || cachedFlags.length > 0
    );
    // Whether the last fetch got no answer at all (blocked, offline, PostHog
    // down), as opposed to an answer that says a flag is off.
    const [flagsUnreachable, setFlagsUnreachable] = createSignal(!connected);

    const unsub = analytics.posthog.onFeatureFlags((flags, _, ctx) => {
      // Flags usually arrive after first paint and swap flagged subtrees,
      // often to lazy views. A transition keeps the painted UI until the new
      // one is ready instead of flashing Suspense fallbacks in between.
      startTransition(() => {
        // Order matters: signals propagate synchronously, so flagsLoaded must
        // only flip after the flag values are in place — the other way around,
        // flag-off fallbacks fire against the still-empty flag list.
        if (!ctx?.errorsLoading) {
          setFeatureFlags(flags);
        }
        setFlagsUnreachable(ctx?.errorsLoading === true);
        setFlagsLoaded(true);
      }).catch((error) => Telemetry.error(error, { surface: 'feature-flags' }));
    });

    onCleanup(unsub);
||||||| 969dd62ca1

    // PostHog only reports flags once `/flags` answers, but it already serves
    // the flags it cached on the previous visit. Starting from that cache means
    // returning users paint flagged UI once, not flags-off first and then again
    // when the answer lands (e.g. soup lists reloading on a transport swap).
    const cachedFlags = analytics.posthog.featureFlags?.getFlags() ?? [];
    const [featureFlags, setFeatureFlags] = createSignal<string[]>(
      cachedFlags,
      { equals: false }
    );
    // A build that never starts PostHog (no API key, or the Vite dev server)
    // never fetches flags, so no answer will come: it starts where an
    // unreachable PostHog ends up, every flag without an override off.
    const posthogStarted = analytics.posthog.__loaded;
    // Distinguishes "flags not fetched yet" from "no flags enabled": both
    // leave featureFlags empty, but destructive flag-off fallbacks (e.g.
    // RedirectSplit) must not fire before the answer arrives. Set even on
    // errorsLoading so a PostHog outage degrades to flags-off, not a hang.
    const [flagsLoaded, setFlagsLoaded] = createSignal(
      !posthogStarted || cachedFlags.length > 0
    );
    // Whether the last fetch got no answer at all (blocked, offline, PostHog
    // down), as opposed to an answer that says a flag is off.
    const [flagsUnreachable, setFlagsUnreachable] = createSignal(
      !posthogStarted
    );

    const unsub = analytics.posthog.onFeatureFlags((flags, _, ctx) => {
      // Flags usually arrive after first paint and swap flagged subtrees,
      // often to lazy views. A transition keeps the painted UI until the new
      // one is ready instead of flashing Suspense fallbacks in between.
      startTransition(() => {
        // Order matters: signals propagate synchronously, so flagsLoaded must
        // only flip after the flag values are in place — the other way around,
        // flag-off fallbacks fire against the still-empty flag list.
        if (!ctx?.errorsLoading) {
          setFeatureFlags(flags);
        }
        setFlagsUnreachable(ctx?.errorsLoading === true);
        setFlagsLoaded(true);
      }).catch((error) => Telemetry.error(error, { surface: 'feature-flags' }));
    });

    onCleanup(unsub);
=======
    const flags = featureFlagSource();
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b

    // PostHog skips its `/flags` request for a project that has no flags, and
    // then never reports any, so nothing would stop loading. Asking makes the
    // answer arrive either way. It does nothing once flags are loaded or a
    // request is under way.
    if (connected) {
      analytics.posthog.featureFlags?.ensureFlagsLoaded();
    }

    return {
      instance: analytics.posthog,
<<<<<<< HEAD
      connected,
      featureFlags,
      flagsLoaded,
      flagsUnreachable,
||||||| 969dd62ca1
      featureFlags,
      flagsLoaded,
      flagsUnreachable,
=======
      /** Whether the feature-flag source has answered (see `FeatureFlagSource`). */
      flagsLoaded: flags.loaded,
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    };
  });

type FeatureFlagResult<T> = {
  enabled: boolean;
  payload: T;
  loading: boolean;
};

type FeatureFlagOpts<T> = {
  fallbackPayload?: T;
  /**
   * Treat the flag as on when the flag source could not be reached and holds
   * no earlier answer for it; an answer of "off" still wins. For pages
   * anonymous visitors depend on, which a blocked flag request must not take
   * down.
   */
  enabledWhenUnreachable?: boolean;
};

/** A remote flag, read reactively from the build's `FeatureFlagSource`. */
export function useFeatureFlag<T extends JsonType>(
  flag: RemoteFlag,
  opts?: FeatureFlagOpts<T>
): Accessor<FeatureFlagResult<T | undefined>> {
  const flags = featureFlagSource();

  return createMemo(
    () => {
      const fallbackPayload = opts?.fallbackPayload;

<<<<<<< HEAD
      if (override !== undefined) {
        return { enabled: override, payload: fallbackPayload, loading: false };
      }

      // What the flag is while PostHog has no answer for it: still loading, no
      // such key, or no PostHog at all. An answer of "off" still wins.
      const unanswered = remote?.fallback ?? false;

      if (!posthog.connected) {
        return {
          enabled: unanswered || opts?.enabledWhenUnreachable === true,
          payload: fallbackPayload,
          loading: false,
        };
      }

      if (!posthog.flagsLoaded()) {
        return { enabled: unanswered, payload: fallbackPayload, loading: true };
||||||| 969dd62ca1
      if (override !== undefined) {
        return { enabled: override, payload: fallbackPayload, loading: false };
      }

      if (!posthog.flagsLoaded()) {
        return { enabled: false, payload: fallbackPayload, loading: true };
=======
      if (!flags.loaded()) {
        return { enabled: false, payload: fallbackPayload, loading: true };
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
      }

      const unreachableDefault =
        opts?.enabledWhenUnreachable === true && flags.unreachable();

      return {
        enabled: flags.read(flag.key) ?? (unanswered || unreachableDefault),
        payload: (flags.payload(flag.key) as T | undefined) ?? fallbackPayload,
        loading: false,
      };
    },
    undefined,
    {
      equals: (prev, next) =>
        prev.enabled === next.enabled &&
        prev.payload === next.payload &&
        prev.loading === next.loading,
    }
  );
}

type ShowFeatureFlagProps<T> = {
  flag: RemoteFlag;
  fallback?: JSX.Element;
  fallbackPayload?: T;
  children: JSX.Element;
};

export const ShowFeatureFlag = <T extends JsonType>(
  props: ShowFeatureFlagProps<T>
) => {
  const flag = useFeatureFlag(props.flag, {
    fallbackPayload: props.fallbackPayload,
  });

  return (
    <Show when={flag().enabled} fallback={props.fallback}>
      {props.children}
    </Show>
  );
};
