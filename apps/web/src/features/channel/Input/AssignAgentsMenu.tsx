import { t } from '@app/lib/i18n';
import { AgentOfflineBadge } from '@core/component/AgentOfflineBadge';
import { UserIcon } from '@core/component/UserIcon';
import { fireAndForget } from '@core/util/fireAndForget';
import RobotIcon from '@icon/system/regular/robot.svg';
import type { MessageParent } from '@service-storage/messages';
import { Dropdown } from '@ui';
import { createSignal, For, Show } from 'solid-js';
import { useAgentMentionUsers } from '../use-agent-mention-users';
import { useMessageBotMentionUsers } from '../use-channel-bot-mention-users';
import type { ChannelInputHandle } from './types';

/**
 * Picks several agents for one message. Each becomes a mention in the
 * composer's draft, so sending it starts every agent in the same thread.
 */
export function AssignAgentsMenu(props: {
  parent: MessageParent;
  input: ChannelInputHandle;
}) {
  const [open, setOpen] = createSignal(false);
  const [mentioned, setMentioned] = createSignal<ReadonlySet<string>>(
    new Set()
  );
  const [picked, setPicked] = createSignal<ReadonlySet<string>>(new Set());
  const bots = useMessageBotMentionUsers(() => props.parent, open);
  const agents = useAgentMentionUsers(bots);

  const togglePicked = (id: string, checked: boolean) =>
    setPicked((current) => {
      const next = new Set(current);
      if (checked) next.add(id);
      else next.delete(id);
      return next;
    });

  // Mentions go in once the menu closes: inserting one moves focus into the
  // editor, which would close the menu after the first agent.
  const handleOpenChange = (next: boolean) => {
    if (next) {
      const mentions = props.input.snapshot().mentions;
      setMentioned(new Set(mentions.map((mention) => mention.itemId)));
      setPicked(new Set<string>());
    } else {
      const chosen = agents().filter((agent) => picked().has(agent.id));
      fireAndForget(props.input.insertUserMentions(chosen), 'assign-agents');
    }
    setOpen(next);
  };

  return (
    <Dropdown open={open()} onOpenChange={handleOpenChange}>
      <Dropdown.Trigger variant="ghost" size="xs">
        <RobotIcon class="size-3 touch:size-6 shrink-0" />
        {t('channelComposer.assignAgents')}
      </Dropdown.Trigger>
      <Dropdown.Content
        class="min-w-48 max-w-72 max-h-80 overflow-y-auto"
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          props.input.focus();
        }}
      >
        <Dropdown.Group>
          <For each={agents()}>
            {(agent) => (
              <Dropdown.CheckboxItem
                checked={mentioned().has(agent.id) || picked().has(agent.id)}
                disabled={mentioned().has(agent.id) || agent.offline}
                closeOnSelect={false}
                onChange={(checked) => togglePicked(agent.id, checked)}
              >
                <UserIcon
                  id={agent.id}
                  name={agent.name}
                  photoUrl={agent.photoUrl}
                  size="sm"
                  suppressClick
                />
                <span class="min-w-0 flex-1 truncate">{agent.name}</span>
                <Show when={agent.offline}>
                  <AgentOfflineBadge />
                </Show>
              </Dropdown.CheckboxItem>
            )}
          </For>
        </Dropdown.Group>
      </Dropdown.Content>
    </Dropdown>
  );
}
