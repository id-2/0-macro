import { queryClient } from '@queries/client';
import type { BotSkillsResponse } from '@service-cognition/generated/schemas/botSkillsResponse';
import type { SkillsResponse } from '@service-cognition/generated/schemas/skillsResponse';
import {
  keepPreviousData,
  queryOptions,
  useQuery,
} from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import type { SkillsSource } from '../context/bot-profile-context';
import { botSkills } from '../core/skills';
import { bothReads, outcomeOf, read, readOf, send } from './http';
import { botProfileKeys } from './keys';

const HOST = 'cognition-service';

function skillsQueryOptions(search: string) {
  return queryOptions({
    queryKey: botProfileKeys.skills(search).queryKey,
    queryFn: ({ signal }) =>
      read<SkillsResponse>(
        HOST,
        search ? `/skills?query=${encodeURIComponent(search)}` : '/skills',
        signal
      ),
    placeholderData: keepPreviousData,
  });
}

function switchesQueryOptions(botId: string) {
  return queryOptions({
    queryKey: botProfileKeys.skillSwitches(botId).queryKey,
    queryFn: ({ signal }) =>
      read<BotSkillsResponse>(HOST, `/bots/${botId}/skills`, signal),
    refetchOnMount: 'always',
  });
}

export function useSkillsSource(
  botId: Accessor<string>,
  search: Accessor<string>
): SkillsSource {
  const skills = useQuery(() => skillsQueryOptions(search()));
  const switches = useQuery(() => switchesQueryOptions(botId()));

  return {
    // Without its switches a bot's skill that is off would read as on.
    skills: bothReads(
      readOf(skills, (all) => all.skills),
      readOf(switches, (all) => all.skills),
      botSkills
    ),
    setEnabled: async (skillId, enabled) => {
      const id = botId();
      const sent = await send(
        HOST,
        'PUT',
        `/bots/${id}/skills/${encodeURIComponent(skillId)}`,
        { enabled }
      );
      await queryClient.invalidateQueries({
        queryKey: botProfileKeys.skillSwitches(id).queryKey,
      });
      return outcomeOf(sent);
    },
  };
}
