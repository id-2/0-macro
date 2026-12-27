import { ProviderIcon } from '@core/component/AI/component/ProviderIcon';
import { EntityIcon } from '@core/component/EntityIcon';
import { Show } from 'solid-js';
import { useAgentSession } from '../context/AgentSessionContext';

/** The logo of the session's model; a plain chat for a personal bot, whose
 *  model is Rox's choice and shown nowhere. */
export function SessionModelIcon() {
  const { shownModel, personalBot } = useAgentSession();
  return (
    <Show
      when={!personalBot()}
      fallback={<EntityIcon targetType="chat" size="xs" class="shrink-0" />}
    >
      <ProviderIcon model={shownModel()} class="size-4 shrink-0" />
    </Show>
  );
}
