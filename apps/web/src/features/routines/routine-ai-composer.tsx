import { useDefaultTimeZone } from '@app/features/calendar-time-zone/calendar-time-zone';
import { type Accessor, onCleanup } from 'solid-js';
import { RoutineDescribe } from './components/routine-describe';
import type { ScheduleDraft } from './core/draft';
import type { TaskPlanControls } from './primitives/task-plan';
import {
  type ComposerContext,
  composeRoutine,
} from './queries/compose-routine';
import { useExtensionToolChoices } from './routine-extension-tools';

/** What the composer tells AI when it drafts: what it may write. */
export function useComposerContext(options: {
  defaultModel: Accessor<string>;
  decisionsEnabled: Accessor<boolean>;
}): () => ComposerContext {
  const defaultTimeZone = useDefaultTimeZone();
  const extensionTools = useExtensionToolChoices();
  return () => ({
    timezone: defaultTimeZone(),
    defaultModel: options.defaultModel(),
    decisions: options.decisionsEnabled(),
    codeSteps: true,
    extensionTools: extensionTools(),
  });
}

/** Draft a new routine from a description. */
export function RoutineAiComposer(props: {
  /** Use a drafted routine, remembering the description it came from. */
  apply(draft: ScheduleDraft, description: string): void;
  current: Accessor<ScheduleDraft>;
  /** Previews what AI would do for the description, before drafting. */
  taskPlan?: Pick<TaskPlanControls, 'preview' | 'leftTask' | 'forgetTask'>;
  initialDescription?: string;
  defaultModel: string;
  decisionsEnabled: boolean;
  disabled?: boolean;
  inline?: boolean;
}) {
  const context = useComposerContext({
    defaultModel: () => props.defaultModel,
    decisionsEnabled: () => props.decisionsEnabled,
  });
  // Leaving for a template or a blank routine discards a draft still on its
  // way, so it can't replace what the user picked, and it isn't sent again.
  const left = new AbortController();
  onCleanup(() => left.abort());
  const describe = async (description: string) => {
    const draft = await composeRoutine(description, context(), left.signal);
    if (left.signal.aborted) return undefined;
    if (typeof draft === 'string') return draft;
    props.apply(
      {
        ...draft,
        name: draft.name || props.current().name,
        enabled: props.current().enabled ?? false,
      },
      description
    );
    return undefined;
  };
  return (
    <RoutineDescribe
      onDescribe={describe}
      onPreview={props.taskPlan?.preview}
      initialValue={props.taskPlan?.leftTask() ?? props.initialDescription}
      disabled={props.disabled}
      inline={props.inline}
    />
  );
}
