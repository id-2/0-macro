import { useAnalytics } from '@app/lib/analytics/analytics-context';
import { featureFlagSource } from '@app/lib/feature-flags/source';
import type { RemoteFlag } from '@core/constant/featureFlags';
import { createAssertedContextProvider } from '@core/context/createContext';
import type { JsonType } from 'posthog-js';
import { type Accessor, createMemo, type JSX, Show } from 'solid-js';

export const [PosthogProvider, usePosthog, useOptionalPosthog] =
  createAssertedContextProvider('PosthogProvider', () => {
    const analytics = useAnalytics();
    const flags = featureFlagSource();

    // PostHog skips its `/flags` request for a project that has no flags, and
    // then never reports any, so nothing would stop loading. Asking makes the
    // answer arrive either way. It does nothing once flags are loaded or a
    // request is under way.
    if (analytics.posthog.__loaded) {
      analytics.posthog.featureFlags?.ensureFlagsLoaded();
    }

    return {
      instance: analytics.posthog,
      /** Whether the feature-flag source has answered (see `FeatureFlagSource`). */
      flagsLoaded: flags.loaded,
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

/**
 * A remote flag, read reactively from the build's `FeatureFlagSource`. Without
 * an answer it is the flag's fallback: on for a product capability, off for a
 * switch.
 */
export function useFeatureFlag<T extends JsonType>(
  flag: RemoteFlag,
  opts?: FeatureFlagOpts<T>
): Accessor<FeatureFlagResult<T | undefined>> {
  const flags = featureFlagSource();

  return createMemo(
    () => {
      const fallbackPayload = opts?.fallbackPayload;

      // What the flag is while the source has no answer for it: still loading,
      // no such key, or no source at all. An answer of "off" still wins.
      const unanswered = flag.fallback;

      if (!flags.loaded()) {
        return { enabled: unanswered, payload: fallbackPayload, loading: true };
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
