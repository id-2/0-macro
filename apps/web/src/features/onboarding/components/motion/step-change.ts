import { transitionOnboardingStep } from './step-transition';

/**
 * Swap one step's content for the next. Returns a cancel for an interrupted change.
 */
export function animateStepChange(
  content: HTMLElement,
  _from: string,
  _to: string,
  commit: () => void
): () => void {
  return transitionOnboardingStep(content, commit);
}

/** After a swap: back to the top, focus on the new step's heading. */
export function focusStepHeading(content: HTMLElement, smooth = false) {
  content.closest('[data-onboarding-scroll]')?.scrollTo({
    top: 0,
    behavior:
      smooth && !window.matchMedia('(prefers-reduced-motion: reduce)').matches
        ? 'smooth'
        : 'instant',
  });
  content.querySelector('h1')?.focus({ preventScroll: true });
}
