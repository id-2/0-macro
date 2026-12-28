import { t } from '@app/lib/i18n';
import ShieldCheck from '@icon/system/regular/shield-check.svg';
import { Button, Card, Item } from '@ui';
import { Show } from 'solid-js';

export type ToolApprovalCardProps = {
  /** What the agent wants to do, e.g. `read your email`. */
  action: string;
  /**
   * What approving for good would let the requester do without asking, e.g.
   * `use your Linear account`. Absent when it cannot be offered.
   */
  standing?: string;
  /** Who prompted the turn; absent for a bot on nobody's behalf. */
  requester?: string;
  /** The owner prompted the turn: a call they confirm even in their own. */
  ownTurn?: boolean;
  /** The session's owner, whose access the call spends. */
  owner: string;
  /** The viewer is the owner. */
  canApprove: boolean;
  /** The viewer may give up waiting on the owner. */
  canCancel: boolean;
  /** The title of the subagent run that made the call, when a subagent did. */
  subagent?: string;
  /** An answer is on the wire. */
  disabled?: boolean;
  onApprove: () => void;
  onApproveAlways: () => void;
  onDeny: () => void;
  onCancel: () => void;
};

/**
 * A tool call held for the session owner: approve or decline for them,
 * "waiting for the owner" with a way out for everyone else.
 */
export function ToolApprovalCard(props: ToolApprovalCardProps) {
  const asker = () => props.requester ?? t('agentSession.aBot');
  return (
    <Card
      variant="filled"
      depth={3}
      role="region"
      aria-label={t('agentSession.approvalRequest')}
      class="overflow-hidden text-ink"
    >
      <Card.Header class="pb-2">
        <Item class="items-start gap-3 border-0 p-0">
          <Item.Media>
            <ShieldCheck />
          </Item.Media>
          <Item.Content class="gap-0.5">
            <Show when={props.subagent}>
              {(title) => (
                <p
                  class="text-xs leading-4 text-ink-muted [overflow-wrap:anywhere]"
                  data-tool-approval-subagent
                >
                  {t('agentPermissionsChat.fromSubagent', { title: title() })}
                </p>
              )}
            </Show>
            <Card.Title>
              {props.canApprove
                ? t('agentSession.approvalNeeded')
                : t('agentSession.waitingOwner', { owner: props.owner })}
            </Card.Title>
            <Card.Description class="leading-5 [overflow-wrap:anywhere]">
              {props.ownTurn
                ? t('agentSession.agentWants', { action: props.action })
                : t('agentSession.askedAgent', {
                    name: asker(),
                    action: props.action,
                  })}
            </Card.Description>
            <Show when={props.canApprove && props.standing}>
              {(standing) => (
                <Card.Metadata class="mt-0.5 leading-4 [overflow-wrap:anywhere]">
                  {props.ownTurn
                    ? t('agentSession.alwaysAllowAgent', { action: standing() })
                    : t('agentSession.alwaysAllowPerson', {
                        name: asker(),
                        action: standing(),
                      })}
                </Card.Metadata>
              )}
            </Show>
          </Item.Content>
        </Item>
      </Card.Header>
      <Card.Footer class="border-0 pt-0">
        <Show
          when={props.canApprove}
          fallback={
            <Show when={props.canCancel}>
              <Button
                type="button"
                size="md"
                variant="secondary"
                class="ml-auto"
                disabled={props.disabled}
                onClick={() => props.onCancel()}
              >
                {t('common.cancel')}
              </Button>
            </Show>
          }
        >
          <Button
            type="button"
            size="md"
            variant="ghost"
            disabled={props.disabled}
            onClick={() => props.onDeny()}
          >
            {t('agentSession.decline')}
          </Button>
          <Card.Actions class="ml-auto">
            <Show when={props.standing}>
              <Button
                type="button"
                size="md"
                variant="ghost"
                disabled={props.disabled}
                onClick={() => props.onApproveAlways()}
              >
                {t('agentSession.alwaysAllow')}
              </Button>
            </Show>
            <Button
              type="button"
              size="md"
              variant="secondary"
              disabled={props.disabled}
              onClick={() => props.onApprove()}
            >
              {t('agentSession.approve')}
            </Button>
          </Card.Actions>
        </Show>
      </Card.Footer>
    </Card>
  );
}
