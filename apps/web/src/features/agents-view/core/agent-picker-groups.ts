import { interfaceLanguage } from '@app/lib/i18n';
import { type RosterAgent, rosterForAgentPicker } from './roster';

const tr = (ru: string, en: string) => (interfaceLanguage() === 'en' ? en : ru);

/** Keep ready-to-use choices ahead of agents that need setup. */
export function agentPickerGroups(roster: readonly RosterAgent[]) {
  const agents = rosterForAgentPicker(roster);
  return [
    {
      id: 'builtin' as const,
      get label() {
        return tr('Встроенные', 'Built-in');
      },
      agents: agents.filter(
        (agent) => !agent.unavailableReason && agent.share === 'system'
      ),
    },
    {
      id: 'personal' as const,
      // A powered-off computer's agent is still one of yours, just off.
      get label() {
        return tr('Ваши агенты', 'Your agents');
      },
      agents: agents.filter(
        (agent) =>
          (!agent.unavailableReason || agent.poweredOff) &&
          agent.share !== 'system'
      ),
    },
    {
      id: 'connection' as const,
      get label() {
        return tr('Требует подключения', 'Needs connection');
      },
      agents: agents.filter(
        (agent) => agent.unavailableReason && !agent.poweredOff
      ),
    },
  ].filter((group) => group.agents.length > 0);
}
