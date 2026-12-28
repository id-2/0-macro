import { t } from '@app/lib/i18n';
import { MessageAdditionProvider } from '@channel/Message/context';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { thrownResultErrorHasCode } from '@core/util/result';
import {
  invalidateSuggestedEdits,
  useDecideSuggestedEditMutation,
  useSuggestedEditsQuery,
} from '@queries/messages/suggested-edits';
import type { MessageListItem } from '@service-storage/messages';
import type {
  SuggestedEdit,
  SuggestedEditDecision,
  SuggestedEditFailureCode,
} from '@service-storage/suggested-edits';
import { Button } from '@ui';
import { createEffect, createMemo, on, type ParentProps, Show } from 'solid-js';
import { match } from 'ts-pattern';

const FAILURES: Record<SuggestedEditFailureCode, () => string> = {
  text_changed: () => t('common.suggestedEditTextChanged'),
  text_gone: () => t('common.suggestedEditTextGone'),
  busy: () => t('common.suggestedEditBusy'),
  already_decided: () => t('common.suggestedEditAlreadyDecided'),
  unsupported: () => t('common.suggestedEditUnsupported'),
  write_failed: () => t('common.suggestedEditWriteFailed'),
};

function failureText(error: unknown): string {
  for (const [code, text] of Object.entries(FAILURES))
    if (thrownResultErrorHasCode(error, code)) return text();
  return t('common.suggestedEditFailed');
}

function statusText(status: SuggestedEdit['status']): string {
  return match(status)
    .with('pending', () => t('common.suggestedEditPending'))
    .with('applying', () => t('common.suggestedEditApplying'))
    .with('accepted', () => t('common.suggestedEditAccepted'))
    .with('rejected', () => t('common.suggestedEditRejected'))
    .exhaustive(() => '');
}

/** A suggested edit under the reply that carries it. */
export function SuggestedEditCard(props: {
  edit: SuggestedEdit;
  /** Whether the viewer may edit the document. */
  canDecide: boolean;
  /** The decision being sent, which holds both buttons. */
  deciding?: SuggestedEditDecision;
  onDecide: (decision: SuggestedEditDecision) => void;
}) {
  const undecided = () =>
    props.edit.status === 'pending' || props.edit.status === 'applying';
  return (
    <section
      class="mt-1 flex min-w-0 flex-col gap-1.5 rounded-md border border-edge-muted p-2 text-sm"
      aria-label={t('common.suggestedEdit')}
      data-suggested-edit={props.edit.messageId}
      data-status={props.edit.status}
    >
      <div class="max-h-60 overflow-y-auto whitespace-pre-wrap break-words">
        <span class="sr-only">{t('common.suggestedEditBefore')} </span>
        <del class="block text-ink-muted">{props.edit.originalText}</del>
        <span class="sr-only">{t('common.suggestedEditAfter')} </span>
        <ins class="mt-1 block text-ink no-underline">
          {props.edit.replacementText}
        </ins>
      </div>
      <div class="flex flex-wrap items-center justify-end gap-1.5">
        <span class="mr-auto text-xs text-ink-muted" role="status">
          {statusText(props.edit.status)}
        </span>
        <Show when={props.canDecide && undecided()}>
          <div class="flex items-center gap-1.5">
            <Show when={props.edit.status === 'pending'}>
              <Button
                size="xs"
                variant="ghost"
                disabled={props.deciding !== undefined}
                onClick={() => props.onDecide('reject')}
              >
                {t('common.suggestedEditReject')}
              </Button>
            </Show>
            {/* One that stays "applying" was interrupted; accepting finishes it. */}
            <Button
              size="xs"
              variant="secondary"
              disabled={props.deciding !== undefined}
              onClick={() => props.onDecide('accept')}
            >
              {t('common.suggestedEditAccept')}
            </Button>
          </div>
        </Show>
      </div>
    </section>
  );
}

/**
 * Whether an agent's reply is, or may be, in a discussion on text. One whose
 * text was deleted keeps its suggestions readable.
 */
function mayHoldSuggestions(root: MessageListItem): boolean {
  if (root.parent.type !== 'document') return false;
  // An empty `detached_text` is a deleted text nobody kept a copy of.
  const onText =
    root.state?.anchor?.type === 'markdown' ||
    root.state?.detached_text != null;
  if (!onText) return false;
  const { preview, reply_count } = root.thread;
  return (
    preview.length < reply_count ||
    preview.some((reply) => reply.sender_id.startsWith('bot|'))
  );
}

/** Shows the edits suggested in a discussion under the replies around it. */
export function SuggestedEditsProvider(
  props: ParentProps<{ root: MessageListItem; canDecide: boolean }>
) {
  const documentId = () => props.root.parent.id;
  const rootId = () => props.root.id;
  const enabled = () => mayHoldSuggestions(props.root);
  const query = useSuggestedEditsQuery(documentId, rootId, enabled);
  const decide = useDecideSuggestedEditMutation((error) =>
    toast.failure(failureText(error))
  );
  createEffect(
    on(
      () => props.root.thread.latest_reply_at,
      () => {
        if (enabled())
          fireAndForget(
            invalidateSuggestedEdits(documentId(), rootId()),
            'suggested-edits'
          );
      },
      { defer: true }
    )
  );
  const send = (messageId: string, decision: SuggestedEditDecision) =>
    decide.mutate({
      documentId: documentId(),
      rootId: rootId(),
      messageId,
      decision,
    });
  return (
    <MessageAdditionProvider
      value={(message) => {
        const edit = createMemo(() =>
          query.isSuccess
            ? query.data.find((item) => item.messageId === message.messageId)
            : undefined
        );
        return (
          <Show when={edit()}>
            {(shown) => (
              <SuggestedEditCard
                edit={shown()}
                canDecide={props.canDecide}
                deciding={
                  decide.isPending ? decide.variables?.decision : undefined
                }
                onDecide={(decision) => send(message.messageId, decision)}
              />
            )}
          </Show>
        );
      }}
    >
      {props.children}
    </MessageAdditionProvider>
  );
}
