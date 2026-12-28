/**
 * Resolved permission outcomes in the transcript. Pending decisions live
 * above the composer so there is only one place to answer them.
 */

import { t } from '@app/lib/i18n';
import type { MessagePart } from '@service-agent-fold/generated/types';
import { Show } from 'solid-js';
import { match } from 'ts-pattern';
import { ToolCard } from '../../ui';

export function PermissionPart(props: {
  part: Extract<MessagePart, { kind: 'permission' }>;
}) {
  const outcome = () => {
    const resolved = props.part.outcome;
    if (resolved.kind === 'pending') {
      return t('agentSession.noLongerWaiting');
    }
    if (resolved.kind === 'cancelled') return t('agentSession.cancelled');
    if (resolved.kind === 'errored') return t('agentSession.failed');
    if (resolved.kind === 'unrecognized') return t('agentSession.answered');
    const chosen = props.part.options.find(
      (option) => option.id === resolved.optionId
    );
    if (!chosen) return t('agentSession.answered');
    return match(chosen.kind)
      .with('allow_once', () => t('agentSession.allowedOnce'))
      .with('allow_always', () => t('agentSession.alwaysAllowed'))
      .with('reject_once', () => t('agentSession.denied'))
      .with('reject_always', () => t('agentSession.denialRemembered'))
      .exhaustive();
  };

  return (
    <Show when={props.part.outcome.kind !== 'pending'}>
      <ToolCard
        title={t('agentSession.permission')}
        trailing={<span class="text-ink">{outcome()}</span>}
        status="completed"
      />
    </Show>
  );
}
