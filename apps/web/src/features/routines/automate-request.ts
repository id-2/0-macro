import { openAgentsPage } from '@app/features/agents-view/primitives/open-page';
import { t } from '@app/lib/i18n';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { useHasPaidAccess } from '@core/auth/license';
import { defaultModelForPlan } from '@core/component/AI/constant';
import { toast } from '@core/component/Toast/Toast';
import { stripAgentContext } from '@rox-one/lexical-core/utils/parsers';
import { clampDescription } from './core/routine-draft';
import { composeRoutine } from './queries/compose-routine';
import { useComposerContext } from './routine-ai-composer';
import { startRoutineDraft } from './routine-draft-start';

/**
 * What a chat request asks for, as the description the routine composer
 * drafts from: its text parts without the context the app attached, clamped
 * to the composer's limit. Undefined when nothing is left to automate.
 */
export function automationRequest(
  parts: readonly { kind: string; text?: string }[]
): string | undefined {
  const text = parts
    .flatMap((part) =>
      part.kind === 'text' && part.text ? [stripAgentContext(part.text)] : []
    )
    .join('\n');
  return clampDescription(text) || undefined;
}

/**
 * The last request sent to be automated, from any chat: only it opens, so one
 * answering late doesn't replace a newer draft.
 */
let latestAutomation = 0;

/**
 * Turn a chat request into a new routine: AI drafts it from the request, and
 * the new routine's page opens with that draft for review. The existing
 * Routines creator, not a builder of its own.
 */
export function useAutomateRequest(): (request: string) => Promise<void> {
  const layout = useSplitLayout();
  const hasPaidAccess = useHasPaidAccess();
  const context = useComposerContext({
    defaultModel: () => defaultModelForPlan(hasPaidAccess()),
    decisionsEnabled: () => true,
  });
  return async (request) => {
    const id = ++latestAutomation;
    const draft = await toast.promise(composeRoutine(request, context()), {
      loading: t('routineMenu.automating'),
      error: t('routineMenu.automateFailed'),
    });
    if (id !== latestAutomation) return;
    if (typeof draft === 'string') {
      toast.failure(draft);
      return;
    }
    startRoutineDraft({ ...draft, description: request });
    openAgentsPage(layout, 'routines', { routineId: 'new' });
  };
}
