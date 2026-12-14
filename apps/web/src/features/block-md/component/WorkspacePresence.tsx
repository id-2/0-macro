import { t } from '@app/lib/i18n';
import { documentParticipants } from '@core/component/LexicalMarkdown/collaboration/workspace-presence';
import { isBotPrincipalId } from '@core/constant/macroAgent';
import { SyncSourceStatus } from '@rox-one/collaboration/collab/source';
import type { LexicalEditor } from 'lexical';
import {
  type Accessor,
  createContext,
  createMemo,
  Show,
  useContext,
} from 'solid-js';
import { AI_AUTHOR_PREFIX } from '../history/utils';

export const WorkspaceConnection =
  createContext<Accessor<SyncSourceStatus | undefined>>();

export function WorkspacePresence(props: { editor: LexicalEditor }) {
  const status = useContext(WorkspaceConnection);
  const connected = () => status?.() === SyncSourceStatus.Connected;
  const label = () => {
    if (connected()) return t('markdownEditor.wsLive');
    if (status?.() === SyncSourceStatus.Connecting)
      return t('markdownEditor.wsConnecting');
    return t('markdownEditor.wsOffline');
  };
  const peers = createMemo(() => {
    const people = new Set<string>();
    const agents = new Set<string>();
    for (const {
      user: { userId },
    } of documentParticipants(props.editor)) {
      if (!userId) continue;
      // AI writers use the same label contract as the remote cursor overlay.
      const agent =
        isBotPrincipalId(userId) ||
        userId.startsWith(AI_AUTHOR_PREFIX) ||
        userId.endsWith('(AI)');
      (agent ? agents : people).add(userId);
    }
    return { people: people.size, agents: agents.size };
  });
  return (
    <Show when={status?.() !== undefined}>
      <div class="flex flex-wrap items-center gap-2 text-xs text-ink-muted">
        <span class="flex items-center gap-1" role="status">
          <span
            class="size-1.5 rounded-full"
            classList={{
              'bg-green': connected(),
              'bg-ink-muted': !connected(),
            }}
          />
          {label()}
        </span>
        <Show when={connected() && peers().people}>
          <span>{t('markdownEditor.wsPeople', { count: peers().people })}</span>
        </Show>
        <Show when={connected() && peers().agents}>
          <span>{t('markdownEditor.wsAgents', { count: peers().agents })}</span>
        </Show>
      </div>
    </Show>
  );
}
