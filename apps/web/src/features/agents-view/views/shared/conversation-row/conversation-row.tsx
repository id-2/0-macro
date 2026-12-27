import { formatLocale, t } from '@app/lib/i18n';
import { unreadFilterFn } from '@entity/utils/filter';
import RoutineIcon from '@icon/system/regular/clock-clockwise.svg';
import { Show } from 'solid-js';
import { ConversationRowRoot } from '../../../components/conversation-row/root';
import { ConversationRowStatus } from '../../../components/conversation-row/status';
import { ConversationRowTitle } from '../../../components/conversation-row/title';
import { ConversationRowTrailing } from '../../../components/conversation-row/trailing';
import type { ConversationActions } from '../../../context/conversation-actions';
import {
  type ConversationSort,
  sortConversationTimestamp,
} from '../../../core/conversation-list';
import {
  conversationState,
  conversationStateLabel,
} from '../../../core/conversation-state';
import { compactAge } from '../../../core/format-age';
import type { AgentsMode } from '../../../core/mode';
import type { AgentConversationEntity } from '../../../core/recent-conversations';
import { createSeen } from '../../../primitives/create-seen';
import { conversationCodeDetails } from '../../../queries/conversation-code-details';
import { useConversationModel } from '../../../queries/conversation-model';
import { ConversationCodeLink } from '../conversation-code-link/conversation-code-link';

export function ConversationRow(props: {
  conversation: AgentConversationEntity;
  mode: AgentsMode;
  sort: ConversationSort;
  waiting?: boolean;
  active?: boolean;
  actions: ConversationActions;
  onOpen: (event: MouseEvent) => void;
}) {
  const state = () =>
    props.conversation.type === 'agent_session'
      ? conversationState(
          props.conversation.status,
          props.conversation.turnState
        )
      : 'dormant';
  const failed = () =>
    props.conversation.type === 'agent_session' &&
    props.conversation.turnState === 'failed';
  const details = () =>
    props.conversation.type === 'agent_session' && props.mode === 'code'
      ? conversationCodeDetails(props.conversation)
      : undefined;
  const title = () =>
    props.conversation.name ||
    (props.conversation.type === 'agent_session'
      ? t('agentWork.untitledConversation')
      : t('agentWork.untitledChat'));

  const { seen, observe } = createSeen();
  const model = useConversationModel(() => props.conversation, seen);
  const agent = () =>
    props.conversation.type === 'agent_session'
      ? props.conversation.bot?.name
      : undefined;
  const kindLabel = () =>
    props.conversation.type === 'agent_session'
      ? t('agentWork.agent')
      : t('agentWork.chat');
  const statusLabel = () => {
    if (props.conversation.type !== 'agent_session') return undefined;
    return failed()
      ? t('agentWork.rowFailed')
      : conversationStateLabel(state());
  };
  const timestamp = () =>
    sortConversationTimestamp(props.conversation, props.sort);
  const facts = () => {
    const facts: string[] = [];
    const agentName = agent();
    const modelName = model();
    if (agentName) facts.push(t('agentWork.rowAgent', { name: agentName }));
    if (modelName) facts.push(t('agentWork.rowModel', { name: modelName }));
    if (timestamp())
      facts.push(
        t('agentWork.rowUpdated', {
          time: new Date(timestamp()).toLocaleString(formatLocale(), {
            dateStyle: 'medium',
            timeStyle: 'short',
          }),
        })
      );
    return facts;
  };

  return (
    <ConversationRowRoot
      ref={observe}
      statusLabel={statusLabel()}
      facts={facts()}
      id={props.conversation.id}
      title={title()}
      kind={props.mode}
      state={state()}
      failed={failed()}
      unread={unreadFilterFn(props.conversation)}
      waiting={props.waiting}
      untitled={!props.conversation.name}
      active={props.active}
      onOpen={props.onOpen}
    >
      <ConversationRowStatus />
      <ConversationRowTitle
        age={compactAge(timestamp(), Date.now(), formatLocale())}
        detail={model() ?? agent() ?? kindLabel()}
      >
        <Show
          when={
            props.conversation.type === 'agent_session' &&
            props.conversation.source === 'routine'
          }
        >
          <RoutineIcon
            aria-label={t('agentWork.routineRun')}
            class="size-3.5 shrink-0 text-ink-extra-muted"
          />
        </Show>
      </ConversationRowTitle>
      <ConversationRowTrailing>
        <Show when={details()}>
          {(code) => (
            <Show when={code().pullRequest || code().branch}>
              <ConversationCodeLink
                details={code()}
                actions={props.actions}
                onOpenRow={props.onOpen}
              />
            </Show>
          )}
        </Show>
      </ConversationRowTrailing>
    </ConversationRowRoot>
  );
}
