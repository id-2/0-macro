import { formatLocale, t } from '@app/lib/i18n';
import { Button } from '@ui';
import { For, Show } from 'solid-js';
import {
  type ActionRequest,
  contentRows,
  timeLeft,
  type WorkSession,
} from '../core/activity';
import { actionTitle, fieldLabel } from './action-words';

function expiryText(expiresAt: string, now: number): string | undefined {
  const left = timeLeft(expiresAt, now);
  if (!left) return undefined;
  const when = new Intl.RelativeTimeFormat(formatLocale()).format(
    left.value,
    left.unit
  );
  return t('botProfile.requestExpires', { when });
}

/** Something the bot asks to do, with all of its content, for the owner to
 *  approve or reject while there is time. */
export function RequestCard(props: {
  request: ActionRequest;
  /** The work that waits for the answer; undefined while it isn't listed. */
  work: WorkSession | undefined;
  /** The current time, which moves the expiry along. */
  now: number;
  answering: boolean;
  onApprove(): void;
  onDeny(): void;
  /** Absent where that work is on screen already. */
  onOpenWork?(): void;
}) {
  const expiry = () => expiryText(props.request.expiresAt, props.now);
  const answerable = () => !!expiry() && !props.answering;
  const title = () => actionTitle(props.request);

  return (
    <article
      aria-label={title()}
      class="grid min-w-0 gap-3 rounded-xl border border-edge bg-surface px-4 py-3"
      data-action-request={props.request.id}
    >
      <div class="grid min-w-0 gap-1">
        <h3 class="text-sm font-medium break-words text-ink">{title()}</h3>
        <Show when={props.request.recipients.length > 0}>
          <p class="text-sm break-words text-ink">
            {t('botProfile.requestTo', {
              recipients: props.request.recipients.join(', '),
            })}
          </p>
        </Show>
        <Show when={props.request.sites?.join(', ')}>
          {(sites) => (
            <p class="text-sm break-words text-ink">
              {t('botProfile.requestSites', { sites: sites() })}
            </p>
          )}
        </Show>
        <Show when={props.work?.scheduled && props.work}>
          {(run) => (
            <p class="text-sm break-words text-ink-muted">
              {t('botProfile.requestRun', {
                name: run().title || t('botProfile.untitled'),
              })}
            </p>
          )}
        </Show>
        <p class="text-sm text-ink-muted" role="status">
          {expiry() ?? t('botProfile.requestExpired')}
        </p>
      </div>
      <section
        aria-label={t('botProfile.requestContent')}
        // It scrolls, so the keyboard has to reach it.
        tabIndex={0}
        class="grid max-h-80 min-w-0 content-start gap-2 overflow-y-auto rounded-lg border border-edge-muted px-3 py-2 outline-none focus-visible:outline-2 focus-visible:outline-accent"
      >
        <span class="text-xs text-ink-muted">
          {t('botProfile.requestContent')}
        </span>
        <dl class="grid min-w-0 gap-2">
          <For each={contentRows(props.request.content)}>
            {(row) => (
              <div class="grid min-w-0 gap-0.5">
                <dt class="text-xs break-words text-ink-muted">
                  {fieldLabel(row.path, props.request)}
                </dt>
                <dd class="text-sm break-words whitespace-pre-wrap text-ink">
                  {row.text}
                </dd>
              </div>
            )}
          </For>
        </dl>
      </section>
      <div class="flex flex-wrap gap-2">
        <Button
          size="sm"
          variant="primary"
          disabled={!answerable()}
          onClick={() => props.onApprove()}
        >
          {t('botProfile.approve')}
        </Button>
        <Button
          size="sm"
          variant="ghost"
          disabled={!answerable()}
          onClick={() => props.onDeny()}
        >
          {t('botProfile.deny')}
        </Button>
        <Show when={props.onOpenWork}>
          <Button
            size="sm"
            variant="ghost"
            onClick={() => props.onOpenWork?.()}
          >
            {t('botProfile.openWork')}
          </Button>
        </Show>
      </div>
    </article>
  );
}
