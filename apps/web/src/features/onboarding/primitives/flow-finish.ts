import type { PlanTier } from '@app/features/paywall/plans';
import { type Accessor, createSignal } from 'solid-js';
import type {
  CompletionResult,
  OnboardingContext,
} from '../context/onboarding-context';
import { afterOnboardingTarget, sanitizeNext } from '../core/next-target';
import { clearFlowProgress, readSavedNext, saveNext } from './flow-storage';

type FinishCapabilities = Pick<
  OnboardingContext,
  'completeOnboarding' | 'defaultPage' | 'track' | 'notifyFailure'
>;

/**
 * The "leave onboarding" workflow: complete onboarding, then land in the app
 * (the preserved `?next` deep link, or the default page). Onboarding always
 * completes on the free plan; no checkout is part of this flow.
 */
export function createFlowFinish(
  context: FinishCapabilities,
  options: {
    next: Accessor<string | undefined>;
    onNavigate: (target: string) => void;
    /** Rollup stamped onto `onboarding_v4_completed`. */
    completionRollup?: () => {
      emails_connected: number;
      connectors_connected: string[];
    };
  }
) {
  const [finishing, setFinishing] = createSignal(false);

  // The inbox-OAuth callback returns to bare /onboarding, so persist the deep
  // link as soon as it is known; it is read again after the round-trip.
  const persistNext = () => {
    const next = sanitizeNext(options.next());
    if (next) saveNext(next);
  };
  persistNext();

  const afterTarget = () =>
    afterOnboardingTarget(
      [options.next(), readSavedNext()],
      context.defaultPage()
    );

  const trackCompleted = (plan: PlanTier, planSkipped: boolean) => {
    context.track('onboarding_v4_completed', {
      plan,
      plan_skipped: planSkipped,
      emails_connected: 0,
      connectors_connected: [],
      ...options.completionRollup?.(),
    });
  };

  const leave = async (input: {
    skipped: boolean;
    target: string;
    onCompleted: () => void;
  }) => {
    if (finishing()) return;
    setFinishing(true);
    const result = await context
      .completeOnboarding({ skipped: input.skipped })
      .catch((): CompletionResult => ({ t: 'failed' }));
    if (result.t === 'failed') {
      context.notifyFailure(
        'Не удалось завершить настройку — попробуйте ещё раз'
      );
      setFinishing(false);
      return;
    }
    clearFlowProgress();
    input.onCompleted();
    // Stay finishing: the flow now reads as complete, and dropping the flag
    // would let it navigate a second time, after the saved deep link is gone.
    options.onNavigate(input.target);
  };

  // Targets resolve before completing: completion clears the saved deep link.
  const complete = (plan: PlanTier, planSkipped: boolean) =>
    leave({
      skipped: false,
      target: afterTarget(),
      onCompleted: () => trackCompleted(plan, planSkipped),
    });

  return {
    finishing,
    afterTarget,
    persistNext,
    /** Finish on Free and enter the app. */
    finishFree: (planSkipped = false) => complete('free', planSkipped),
    /** Leave from any step, recorded server-side as skipped. */
    bypass: (step: string) =>
      leave({
        skipped: true,
        target: afterTarget(),
        onCompleted: () => context.track('onboarding_v4_bypassed', { step }),
      }),
  };
}
