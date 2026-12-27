import { agentCreatorContent } from '@app/features/agent-creator/agent-creator-content';
import { useCanInviteAgents } from '@app/features/settings/primitives/can-invite-agents';
import { t } from '@app/lib/i18n';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { TOKENS } from '@core/hotkey/tokens';
import RobotIcon from '@phosphor/robot.svg';
import { useIsTeamAdmin } from '@queries/team/teams';
import type { CreatableBlock } from './types';

/**
 * Creates an agent, where "Chat with agent" only opens a session with one.
 * Offered to the people who may invite an agent, as everywhere else.
 */
export function useNewAgentCommand(close: () => void): CreatableBlock {
  const isTeamAdmin = useIsTeamAdmin();
  const canInvite = useCanInviteAgents(isTeamAdmin);
  return {
    id: 'New agent',
    get label() {
      return t('create.newAgentLabel');
    },
    icon: RobotIcon,
    description: () => t('create.newAgentDescription'),
    get launcherHint() {
      return t('create.newAgentHint');
    },
    get actionLabel() {
      return t('create.newAgentDescription');
    },
    keywords: ['new', 'make', 'add', 'invite', 'agent', 'teammate', 'bot'],
    blockName: 'agent',
    enabled: canInvite,
    hotkeyToken: TOKENS.create.newAgent,
    hotkey: 'j',
    keyDownHandler: () => {
      close();
      useSplitLayout().replaceOrInsertSplit(agentCreatorContent());
      return true;
    },
  };
}
