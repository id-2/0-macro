import { invalidateAgents } from '@queries/agents/agents';
import { queryClient } from '@queries/client';

export const TEMPLATE_BOTS_KEY = ['extensions', 'template-bots'];

/** Reads the person's bots again after one was added or updated. */
export function invalidateBots() {
  return Promise.all([
    queryClient.invalidateQueries({ queryKey: TEMPLATE_BOTS_KEY }),
    invalidateAgents(),
  ]);
}
