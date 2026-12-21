import type { ScheduleDraft } from '@app/features/routines/core/draft';
import { createEmptyDraft } from '@app/features/routines/core/routine-draft';
import {
  newScheduleTrigger,
  type RoutineTriggerDraft,
} from '@app/features/routines/core/routine-triggers';
import type { AutomationScenario, ScenarioTrigger } from './catalog';

function toTrigger(
  trigger: ScenarioTrigger,
  timeZone: string
): RoutineTriggerDraft {
  if (trigger.kind === 'event')
    return {
      id: crypto.randomUUID(),
      kind: 'event',
      events: [trigger.event],
    };
  return {
    ...newScheduleTrigger('week', timeZone),
    time: trigger.time,
    daysOfWeek: [...trigger.days],
  };
}

/** The scenario as a routine that the bot runs. It is saved off: its owner
 *  tries it out before turning it on. */
export function automationDraft(
  scenario: AutomationScenario,
  options: {
    botId: string;
    timeZone: string;
    name: string;
    description: string;
    prompt: string;
  }
): ScheduleDraft {
  return {
    ...createEmptyDraft(''),
    name: options.name,
    description: options.description,
    prompt: options.prompt,
    target: { kind: 'agent', agentId: options.botId },
    triggers: [toTrigger(scenario.trigger, options.timeZone)],
    apps:
      scenario.needs === 'linear'
        ? [{ app_slug: 'linear', server_name: 'Linear' }]
        : [],
    enabled: false,
  };
}
