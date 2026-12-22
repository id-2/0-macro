import { t } from '@app/lib/i18n';
import { documentParticipants } from '@core/component/LexicalMarkdown/collaboration/workspace-presence';
import type { PeerActivity } from '@rox-one/collaboration/collab/awareness';
import { SyncSourceStatus } from '@rox-one/collaboration/collab/source';
import { Button } from '@ui';
import type { LexicalEditor } from 'lexical';
import {
  type Accessor,
  createContext,
  createMemo,
  createSignal,
  Index,
  Show,
  useContext,
} from 'solid-js';
import { userLabel } from '../history/utils';
import { documentParticipantsOf } from './document-participants';

export const WorkspaceConnection =
  createContext<Accessor<SyncSourceStatus | undefined>>();

const ACTIVITY_LABEL = {
  reading: 'markdownEditor.wsReading',
  editing: 'markdownEditor.wsEditing',
  commenting: 'markdownEditor.wsCommenting',
  thinking: 'markdownEditor.wsThinking',
} as const satisfies Record<PeerActivity, string>;

export function WorkspacePresence(props: { editor: LexicalEditor }) {
  const status = useContext(WorkspaceConnection);
  const [open, setOpen] = createSignal(false);
  const connected = () => status?.() === SyncSourceStatus.Connected;
  const label = () => {
    if (connected()) return t('markdownEditor.wsLive');
    if (status?.() === SyncSourceStatus.Connecting)
      return t('markdownEditor.wsConnecting');
    return t('markdownEditor.wsOffline');
  };
  const participants = createMemo(() =>
    documentParticipantsOf(documentParticipants(props.editor))
  );
  const agents = () => participants().filter((p) => p.agent).length;
  const people = () => participants().length - agents();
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
        <Show when={connected() && people()}>
          <span>{t('markdownEditor.wsPeople', { count: people() })}</span>
        </Show>
        <Show when={connected() && agents()}>
          <span>{t('markdownEditor.wsAgents', { count: agents() })}</span>
        </Show>
        <Show when={connected() && participants().length}>
          <Button
            size="sm"
            variant="ghost"
            aria-expanded={open()}
            onClick={() => setOpen((value) => !value)}
          >
            {t('markdownEditor.wsParticipants')}
          </Button>
          <Show when={open()}>
            <ul
              class="flex basis-full flex-col gap-1"
              aria-label={t('markdownEditor.wsParticipants')}
            >
              {/* Awareness republishes every peer every few seconds; keep rows by position. */}
              <Index each={participants()}>
                {(participant) => (
                  <li class="flex min-w-0 items-center gap-1.5">
                    <span
                      class="size-1.5 shrink-0 rounded-full"
                      style={{
                        'background-color': `var(--color-${participant().color ?? 'pink'}, var(--color-pink))`,
                      }}
                    />
                    <span class="truncate text-ink">
                      {userLabel(participant().userId)}
                    </span>
                    <span class="shrink-0">
                      {t(ACTIVITY_LABEL[participant().activity])}
                    </span>
                  </li>
                )}
              </Index>
            </ul>
          </Show>
        </Show>
      </div>
    </Show>
  );
}
