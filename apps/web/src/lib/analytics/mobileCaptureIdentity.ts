/** The form of an email the ad platforms match on. PostHog never gets it. */
export const normalizeAnalyticsEmail = (
  email: string | null | undefined
): string => (email ?? '').trim().toLowerCase();
