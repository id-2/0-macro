import { isServer } from 'solid-js/web';
import { isProductionMetaHost } from './metaHost';
import { createDeferredPosthog } from './utilDeferredPosthog';

declare const gtag: (
  command: 'config' | 'event' | 'js',
  targetId: string | Date,
  config?: Record<string, unknown>
) => void;

declare const fbq: (
  command: 'init' | 'track' | 'trackCustom',
  eventName: string,
  params?: Record<string, unknown>,
  options?: { eventID?: string }
) => void;

/** GA4 measurement id. */
const GA_ID = (import.meta.env.VITE_ROX_GA_ID ?? '');

/**
 * Google Ads account id and Conversion Action labels, mirroring the app's
 * `apps/web/src/lib/analytics/googleConversions.ts`. The site fires these
 * directly now that mobile email capture happens here instead of in the app —
 * keep the labels in step with that file.
 */
const GOOGLE_ADS_ID = (import.meta.env.VITE_ROX_GOOGLE_ADS_ID ?? '');

const GOOGLE_CONVERSION_LABELS = {
  /** Mobile web email capture — visitor submitted their email to get a desktop link. */
  mobile_web_lead: '',
} as const;

type GoogleConversionAction = keyof typeof GOOGLE_CONVERSION_LABELS;

/** Meta Pixel standard events the site fires. Account creation is not one of them. */
type MetaStandardEvent = 'Lead';

// The old GTM container (rox-gtm-disabled) was removed: it is unpublished and
// both gtm.js and ns.html returned 404 on every production page load.
const initializeGoogleAnalytics = () => {
  if (!GA_ID) return;
  // Install the dataLayer stub immediately (no network) so gtag()/page_view
  // calls made before the tag script arrives are queued, not lost.
  const gaInit = document.createElement('script');
  // Registering the AW account on page load is what lets gtag pick up ?gclid=…
  // into the _gcl_aw cookie, so a later gtag('event', 'conversion', ...) fire
  // (mobile email capture) can be attributed to the ad click.
  gaInit.innerHTML = `
    window.dataLayer = window.dataLayer || [];
    function gtag(){dataLayer.push(arguments);}
    gtag('js', new Date());
    gtag('config', '${GA_ID}');
    gtag('config', '${GOOGLE_ADS_ID}');
  `;
  document.head.appendChild(gaInit);

  // Fetch gtag.js after first paint; queued dataLayer events drain on load.
  const loadTagScript = () => {
    const gaScript = document.createElement('script');
    gaScript.src = `https://www.googletagmanager.com/gtag/js?id=${GA_ID}`;
    gaScript.async = true;
    document.head.appendChild(gaScript);
  };
  if (document.readyState === 'complete') {
    loadTagScript();
  } else {
    window.addEventListener('load', loadTagScript, { once: true });
  }
};

// Meta Pixel base code is inlined in index.html so it fires before the JS
// bundle parses (cold-load bouncers were silent when init lived here).

// Sends only when both the project key and the ingestion origin are set.
// An empty key sends nothing, and the origin is never a baked proxy.
const initializePosthog = () => {
  const key = import.meta.env.VITE_POSTHOG_API_KEY?.trim();
  const host = import.meta.env.VITE_POSTHOG_HOST?.trim();
  if (!key || !host) return undefined;
  return createDeferredPosthog(key, host);
};

const generateEventId = (): string => {
  if (
    typeof crypto !== 'undefined' &&
    typeof crypto.randomUUID === 'function'
  ) {
    return crypto.randomUUID();
  }
  return `evt_${Date.now()}_${Math.random().toString(36).slice(2)}`;
};

const tryCatch = (callback: VoidFunction, logMessage = 'Error: ') => {
  try {
    callback();
  } catch (e) {
    console.error(logMessage, e);
  }
};

const INITIALIZE_FAIL_ERROR_MESSAGE =
  '[Analytics] Failed to initialize providers:';
const PAGE_VIEW_FAIL_ERROR_MESSAGE = '[Analytics] Failed to send page view';

const createAnalytics = () => {
  // No analytics in dev or during build-time prerendering.
  const disabled = import.meta.env.DEV === true || isServer;
  let posthog: ReturnType<typeof createDeferredPosthog> | undefined;

  const initializeProviders = () => {
    if (disabled) return;

    tryCatch(initializeGoogleAnalytics, INITIALIZE_FAIL_ERROR_MESSAGE);
    // Meta Pixel: base code lives in index.html (fires on cold load before bundle).
    tryCatch(() => {
      posthog = initializePosthog();
    }, INITIALIZE_FAIL_ERROR_MESSAGE);
  };

  initializeProviders();

  const metaEnabled = () =>
    !disabled && isProductionMetaHost(window.location.hostname);

  // The deferred PostHog queue records navigation until the SDK is ready, then
  // its history-change capture takes over without duplicating pageviews.
  const pageView = (path: string) => {
    if (disabled) {
      return;
    }

    tryCatch(() => {
      gtag('event', 'page_view', {
        page_path: path,
        page_location: window.location.href,
      });
    }, PAGE_VIEW_FAIL_ERROR_MESSAGE);

    if (metaEnabled()) {
      tryCatch(() => {
        fbq('track', 'PageView', {}, { eventID: generateEventId() });
      }, PAGE_VIEW_FAIL_ERROR_MESSAGE);
    }

    posthog?.pageView();
  };

  const sendEvent = (
    provider: 'ga' | 'meta' | 'posthog',
    event: string,
    data?: Record<string, unknown>,
    eventId?: string
  ) => {
    if (disabled) {
      return;
    }
    if (provider === 'meta' && !metaEnabled()) {
      return;
    }
    tryCatch(() => {
      switch (provider) {
        case 'ga': {
          gtag('event', event, data);
          break;
        }
        case 'meta': {
          fbq(
            'track',
            event,
            data ?? {},
            eventId ? { eventID: eventId } : undefined
          );
          break;
        }
        case 'posthog': {
          posthog?.capture(event, data);
          break;
        }
      }
    }, `[Analytics] Failed to send event to ${provider}`);
  };

  const track = (event: string, data?: Record<string, unknown>) => {
    if (disabled) {
      return;
    }
    const eventId = generateEventId();
    sendEvent('ga', event, data);
    sendEvent('meta', event, data, eventId);
    sendEvent('posthog', event, data);
  };

  /**
   * Fires a Meta Pixel **standard** event (Lead, …).
   * Meta's optimization models are pre-trained on the standard taxonomy and
   * Ads Manager surfaces these natively in its conversion pickers, so campaign
   * conversions must go through here rather than `track()` (which sends a
   * custom event under whatever name it is given).
   */
  const trackMeta = (
    event: MetaStandardEvent,
    data?: Record<string, unknown>
  ) => {
    if (disabled) {
      return;
    }
    sendEvent('meta', event, data, generateEventId());
  };

  /**
   * Fires a Google Ads conversion. `action` resolves to its `AW-{id}/{label}`
   * send-target; pass `transaction_id` (the submitted email works) so Google
   * dedupes a re-fire from a refresh or a revisit of the same page.
   */
  const trackGoogleConversion = (
    action: GoogleConversionAction,
    data?: { value?: number; currency?: string; transaction_id?: string }
  ) => {
    if (disabled) {
      return;
    }
    tryCatch(() => {
      gtag('event', 'conversion', {
        send_to: `${GOOGLE_ADS_ID}/${GOOGLE_CONVERSION_LABELS[action]}`,
        ...data,
      });
    }, '[Analytics] Failed to send Google Ads conversion:');
  };

  const trackPosthog = (event: string, data?: Record<string, unknown>) => {
    sendEvent('posthog', event, data);
  };

  return {
    pageView,
    track,
    trackPosthog,
    trackMeta,
    trackGoogleConversion,
  };
};

export const analytics = createAnalytics();
