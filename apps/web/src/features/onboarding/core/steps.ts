export const ONBOARDING_STEPS = [
  'welcome',
  'handle',
  'work',
  'personal',
  'tools',
  'team',
  'routines',
] as const;
export type OnboardingStep = (typeof ONBOARDING_STEPS)[number];

/** How the user left a step; analytics records it and skipping can fork. */
export type StepOutcome = 'completed' | 'skipped';

/** The opening slides that share the story stage's measured handoffs. */
export type StoryStep = Extract<OnboardingStep, 'welcome' | 'tools'>;

export const isStoryStep = (step: OnboardingStep): step is StoryStep =>
  step === 'welcome' || step === 'tools';

export function nextOnboardingStep(
  step: OnboardingStep,
  outcome: StepOutcome
): OnboardingStep {
  // Without a first account, offering a second account would be misleading.
  if (step === 'work' && outcome === 'skipped') return 'tools';
  const index = ONBOARDING_STEPS.indexOf(step);
  return ONBOARDING_STEPS[Math.min(index + 1, ONBOARDING_STEPS.length - 1)];
}

export function previousOnboardingStep(
  step: OnboardingStep
): OnboardingStep | undefined {
  const index = ONBOARDING_STEPS.indexOf(step);
  return index > 0 ? ONBOARDING_STEPS[index - 1] : undefined;
}

/** A step name from an earlier flow that may still appear in links. */
export type LegacyOnboardingStep = 'vision' | 'security' | 'plan';
export type OnboardingStepParam = OnboardingStep | LegacyOnboardingStep;

/** A `?step` value that names a current step or a legacy one to migrate. */
export function parseOnboardingStepParam(
  value: unknown
): OnboardingStepParam | undefined {
  const raw = Array.isArray(value) ? value[0] : value;
  if (typeof raw !== 'string') return undefined;
  if (raw === 'vision' || raw === 'security' || raw === 'plan') return raw;
  return ONBOARDING_STEPS.find((step) => step === raw);
}

/**
 * Where to open the flow: saved progress (including legacy names), then a
 * `?step` link, then welcome. A Google sign-up return is passed in as `work`.
 * `teamSkipped` is set when the viewer already belongs to a team.
 */
export function restoreOnboardingStep(
  saved: unknown,
  requestedStep?: unknown,
  options: { teamSkipped?: boolean } = {}
): OnboardingStep {
  const teamSkipped = options.teamSkipped ?? false;
  const resumed = resumeSavedStep(saved, teamSkipped);
  if (resumed) return resumed;
  const requested = parseOnboardingStepParam(requestedStep);
  return (requested && resumeSavedStep(requested, teamSkipped)) ?? 'welcome';
}

/** Migrate in-progress sessions from earlier flows without losing OAuth returns. */
function resumeSavedStep(
  saved: unknown,
  teamSkipped: boolean
): OnboardingStep | undefined {
  if (typeof saved !== 'string') return undefined;
  if (saved === 'email') return 'handle';
  if (saved.startsWith('connect-')) return 'tools';
  if (saved === 'vision' || saved === 'security') return 'handle';
  // The paid-plan step sat after the team step; resume at its successor.
  if (saved === 'plan' || saved === 'building' || saved === 'summary')
    return teamSkipped ? 'routines' : 'team';
  return ONBOARDING_STEPS.find((step) => step === saved);
}
