import { formatLocale, t } from '@app/lib/i18n';
import type { ScheduleDraft } from './draft';
import { draftSteps } from './routine-draft';
import { describeTrigger } from './routine-triggers';
import { aiCallsPerRun, stepHeadline } from './step-headline';

/** What creating a routine will mean, read off its draft. */
export type DraftOutcome = {
  /** What starts it, a trigger each; empty before one is chosen. */
  starts: string[];
  /** Its steps' titles in order; empty before it has any. */
  does: string[];
  /** Whose access it works with, and the apps added to it. */
  access: string[];
  /** What happens once it is created. */
  after: string[];
};

export function draftOutcome(draft: ScheduleDraft): DraftOutcome {
  const triggers = draft.triggers ?? [];
  const steps = draftSteps(draft).filter(
    (step) => step.kind === 'code' || step.instructions.trim()
  );
  const aiCalls = runAiCalls(draft);
  const actsAsOwner =
    draft.dangerouslyOperateAsUser &&
    steps.some((step) => step.kind === 'code');
  return {
    starts: triggers.map(describeTrigger),
    does: steps.map((step) => stepHeadline(step).title),
    access: [
      t('routinesUi.outcomeYourAccess'),
      draft.apps.length
        ? t('routinesUi.outcomeApps', {
            names: new Intl.ListFormat(formatLocale(), {
              type: 'conjunction',
            }).format(draft.apps.map((app) => app.server_name)),
          })
        : t('routinesUi.outcomeNoApps'),
    ],
    after: [
      draft.enabled
        ? t('routinesUi.outcomeStartsItself')
        : t('routinesUi.outcomeStaysOff'),
      ...(aiCalls ? [t('routinesUi.outcomeAiCalls', { count: aiCalls })] : []),
      ...(actsAsOwner ? [t('routinesUi.outcomeAsYou')] : []),
    ],
  };
}

/** AI calls one run makes: its Ask AI step and its triggers' AI check. */
function runAiCalls(draft: ScheduleDraft): number {
  const checked = (draft.triggers ?? []).some(
    (trigger) => trigger.kind === 'event' && trigger.condition?.trim()
  );
  return aiCallsPerRun(draftSteps(draft)) + (checked ? 1 : 0);
}
