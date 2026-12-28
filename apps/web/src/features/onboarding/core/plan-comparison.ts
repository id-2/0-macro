import { t } from '@app/lib/i18n';
import {
  type PlanCatalog,
  type PlanTier,
  planActiveRoutines,
  planModels,
  planOnboarding,
  planStorageLabels,
  planUsageLabels,
} from '../../paywall/plans';

type ComparisonRow = { feature: string; values: Record<PlanTier, string> };

/**
 * Feature comparison shown below the unchanged trial offer, in the interface
 * language. Phones show the same copy in a table that scrolls sideways.
 */
export function planComparison(catalog?: PlanCatalog): ComparisonRow[] {
  const included = t('onboardingPlans.included');
  const notIncluded = t('onboardingPlans.notIncluded');
  const unlimited = t('onboardingPlans.unlimited');
  const noWatermark = t('onboardingPlans.noWatermark');
  return [
    {
      feature: t('onboardingPlans.featureUsage'),
      values: planUsageLabels(),
    },
    {
      feature: t('onboardingPlans.featureInboxes'),
      values: {
        free: t('onboardingPlans.upTo', { count: 2 }),
        premium: unlimited,
        business: unlimited,
        max: unlimited,
      },
    },
    {
      feature: t('onboardingPlans.featureBranding'),
      values: {
        free: t('onboardingPlans.watermark'),
        premium: noWatermark,
        business: noWatermark,
        max: noWatermark,
      },
    },
    { feature: t('onboardingPlans.featureModels'), values: planModels() },
    {
      feature: t('onboardingPlans.featureRoutines'),
      values: planActiveRoutines(catalog),
    },
    {
      feature: t('onboardingPlans.featureStorage'),
      values: planStorageLabels(catalog),
    },
    {
      feature: t('onboardingPlans.featureCalls'),
      values: {
        free: notIncluded,
        premium: included,
        business: included,
        max: included,
      },
    },
    {
      feature: t('onboardingPlans.featureSecurity'),
      values: {
        free: notIncluded,
        premium: notIncluded,
        business: included,
        max: included,
      },
    },
    {
      feature: t('onboardingPlans.featureSupport'),
      values: planOnboarding(),
    },
  ];
}
