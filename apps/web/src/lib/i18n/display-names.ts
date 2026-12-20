import { t } from './i18n';

const DEFAULT_AGENT_SESSION_NAME = 'Agent Session';

/**
 * Localizes backend-persisted default names for agent sessions and chats
 * while keeping user-chosen titles intact.
 */
export function displayAgentSessionTitle(
  name: string | null | undefined,
  kind: 'agent_session' | 'chat' = 'agent_session'
): string {
  const trimmed = name?.trim();
  if (!trimmed) {
    return kind === 'agent_session'
      ? t('common.untitledConversation')
      : t('common.untitledChat');
  }
  if (trimmed === DEFAULT_AGENT_SESSION_NAME) {
    return t('common.agentSessionDefaultTitle');
  }
  return trimmed;
}
