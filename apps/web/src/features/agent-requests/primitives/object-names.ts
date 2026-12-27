import { t } from '@app/lib/i18n';
import { getDisplayName, tryRoxId } from '@core/user';
import { getBotDisplayName } from '@queries/messages/message-sender';
import { isAccessiblePreviewItem, useItemPreview } from '@queries/preview';
import { useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import { messageSubjectQueryOptions } from '../queries/object-access-requests';

/** The agent's name as people know it. */
export const agentName = (agentId: string) =>
  getBotDisplayName(agentId) ||
  getDisplayName(tryRoxId(agentId)) ||
  t('agentObjectAccess.unknownAgent');

/** A document's (or task's) name, once the viewer is known to see it. */
export function useDocumentName(id: Accessor<string>) {
  const [preview] = useItemPreview(() => ({ id: id(), type: 'document' }));
  return () => {
    const item = preview();
    if (!isAccessiblePreviewItem(item)) return undefined;
    return item.name.trim() || t('agentObjectAccess.untitled');
  };
}

/** The subject of one of the viewer's messages, once it was read. */
export function useMessageSubject(
  scopeKey: Accessor<string>,
  id: Accessor<string>
) {
  const subject = useQuery(() => messageSubjectQueryOptions(scopeKey(), id()));
  return () => {
    if (subject.isPending || subject.isError) return undefined;
    return subject.data?.trim() || t('agentObjectAccess.noSubject');
  };
}
