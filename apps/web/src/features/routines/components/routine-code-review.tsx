import { t } from '@app/lib/i18n';
import WarningIcon from '@icon/system/regular/warning-circle.svg';
import { Button } from '@ui';
import { createSignal, For, Show } from 'solid-js';
import type { CodeReview } from '../core/code-review';

/**
 * A routine paused because Macro's SDK changed under its code: why, the
 * update AI proposed (each changed step's code before and after), and
 * approving it, which checks it again and resumes the routine.
 */
export function CodeReviewNotice(props: {
  review: CodeReview;
  pending: boolean;
  onApprove(): void;
}) {
  const [open, setOpen] = createSignal(false);
  return (
    <section
      aria-label={t('routinesUi.codeUpdateNeeded')}
      class="grid min-w-0 gap-3 rounded-xl border border-failure/30 bg-failure-bg px-4 py-3"
    >
      <div class="flex min-w-0 gap-2.5">
        <WarningIcon class="mt-0.5 size-4 shrink-0 text-failure" />
        <div class="grid min-w-0 gap-1">
          <span class="text-sm font-medium text-ink">
            {t('routinesUi.pausedItsCodeNeedsAnUpdate')}
          </span>
          <span class="select-text whitespace-pre-wrap text-sm text-ink-muted">
            {props.review.reason}
          </span>
        </div>
      </div>
      <Show
        when={props.review.proposal}
        fallback={
          <span class="text-xs text-ink-muted">
            {t('routinesUi.askAiOnThisRoutineToUpdate')}
          </span>
        }
      >
        {(proposal) => (
          <>
            <Show when={open()}>
              <For each={proposal().changes}>
                {(change) => (
                  <div class="grid min-w-0 gap-1.5">
                    <span class="text-xs font-medium text-ink-muted">
                      {change.title}
                    </span>
                    <div class="grid min-w-0 gap-2 @[40rem]/routine:grid-cols-2">
                      <CodeBlock
                        label={t('routinesUi.before')}
                        source={change.before}
                      />
                      <CodeBlock
                        label={t('routinesUi.proposed')}
                        source={change.after}
                      />
                    </div>
                  </div>
                )}
              </For>
            </Show>
            <div class="flex flex-wrap gap-2">
              <Button
                size="sm"
                disabled={props.pending}
                onClick={() => props.onApprove()}
              >
                {t('routinesUi.approveAndResume')}
              </Button>
              <Button
                variant="secondary"
                size="sm"
                aria-expanded={open()}
                onClick={() => setOpen(!open())}
              >
                {open()
                  ? t('routinesUi.hideTheUpdate')
                  : t('routinesUi.reviewTheUpdate')}
              </Button>
            </div>
          </>
        )}
      </Show>
    </section>
  );
}

function CodeBlock(props: { label: string; source: string }) {
  return (
    <figure class="grid min-w-0 gap-1">
      <figcaption class="text-xs text-ink-muted">{props.label}</figcaption>
      <pre class="max-h-64 min-w-0 select-text select-children overflow-auto rounded-lg border border-edge-frame bg-control px-3 py-2 font-mono text-xs leading-relaxed text-ink">
        <code>{props.source}</code>
      </pre>
    </figure>
  );
}
