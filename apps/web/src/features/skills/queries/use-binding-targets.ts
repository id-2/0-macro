import { useSchedulesQuery } from '@app/features/routines/queries/schedules';
import { t } from '@app/lib/i18n';
import { useAgentsQuery } from '@queries/agents/agents';
import { queryReadyGate } from '@queries/gate';
import { type Accessor, createMemo } from 'solid-js';
import type { BindingTarget } from '../core/skills-catalog';

/**
 * The agents and routines the person manages, as places to pin a skill. The
 * server finds an agent's skills by its bot id and a routine's by its
 * schedule id, so those are the ids to bind.
 */
export function useBindingTargets(): Accessor<{
  items: BindingTarget[];
  loading: boolean;
  error: boolean;
}> {
  const agents = useAgentsQuery();
  const schedules = useSchedulesQuery(() => true, false);

  return createMemo(() => {
    const items: BindingTarget[] = [];
    if (queryReadyGate(agents)) {
      for (const { bot } of agents.data) {
        items.push({ kind: 'agent', id: bot.id, name: bot.name });
        items.push({ kind: 'teammate', id: bot.id, name: bot.name });
      }
    }
    if (queryReadyGate(schedules)) {
      for (const { id, name } of schedules.data) {
        if (!id) continue;
        items.push({
          kind: 'routine',
          id,
          name: name.trim() || t('skills.bindingUnnamedRoutine'),
        });
      }
    }
    return {
      items,
      loading: agents.isPending || schedules.isPending,
      error: agents.isLoadingError || schedules.isLoadingError,
    };
  });
}
