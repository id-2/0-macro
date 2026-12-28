import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { setAgentSessionArchived } from '@queries/agent-session/entity-mutations';

export async function changeSessionArchiveState(
  sessionId: string,
  archived: boolean
): Promise<boolean> {
  try {
    await setAgentSessionArchived(sessionId, archived);
    return true;
  } catch {
    toast.failure(
      archived
        ? t('agentSession.archiveFailed')
        : t('agentSession.unarchiveFailed')
    );
    return false;
  }
}
