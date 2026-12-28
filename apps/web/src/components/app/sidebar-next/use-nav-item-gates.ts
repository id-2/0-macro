import { useActivityFeedFlag } from '@app/features/activity/use-activity-feed-flag';
import { useCustomersEntry } from '@app/features/crm/customers-entry';
import { useSuggestionsFlag } from '@app/features/suggestions/use-suggestions-flag';
import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { isSpaceHidden } from '@app/signal/global-defaults';
import {
  ENABLE_CALLS,
  enableTasksReviews,
  enableWhatsappLinked,
} from '@core/constant/featureFlags';
import { type Accessor, createMemo } from 'solid-js';
import type { NavItemGates } from './nav-items';
import { useSidebarPrefs } from './use-sidebar-prefs';

/**
 * Subscribes to feature flags so flags that resolve after mount reach the
 * rendered list. Shared by the sidebar's nav and the More menu so the two
 * agree about which apps exist.
 */
export function useNavItemGates(): Accessor<NavItemGates> {
  const suggestions = useSuggestionsFlag();
  const reviews = useFeatureFlag(enableTasksReviews);
  const activity = useActivityFeedFlag();
  const external = useFeatureFlag(enableWhatsappLinked);
  const customers = useCustomersEntry();
  const { prefs } = useSidebarPrefs();

  return createMemo(() => ({
    showForYou: suggestions(),
    showCustomers: customers(),
    showCalls: ENABLE_CALLS,
    showReviews: reviews().enabled,
    showActivity: activity(),
    showExternal: external().enabled,
    isHiddenForAll: isSpaceHidden,
    prefs: prefs(),
  }));
}
