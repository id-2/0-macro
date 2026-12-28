import { DiffCounts } from '@app/components/diff-view';
import { t } from '@app/lib/i18n';
import GitBranchIcon from '@icon/system/regular/git-branch.svg';
import GitPullRequestIcon from '@icon/system/regular/git-pull-request.svg';
import RowsIcon from '@icon/system/regular/rows.svg';
import XIcon from '@icon/system/regular/x.svg';
import { Button } from '@ui';
import { Show } from 'solid-js';
import { pullRequestNumber } from '../core/pull-request';

/** The transcript's hand-off card into the Changes pane. */
export function ChangesReadyCard(props: {
  fileCount: number;
  additions: number;
  deletions: number;
  linkedUrl: string | undefined;
  onReview: () => void;
  onViewPullRequest: (event: MouseEvent) => void;
  onDismiss: () => void;
}) {
  const linkedNumber = () =>
    props.linkedUrl ? pullRequestNumber(props.linkedUrl) : undefined;
  return (
    <section
      class="flex flex-col gap-2.5 rounded-xl bg-surface-1 p-3 shadow-[inset_0_0_0_1px_var(--color-edge-muted)]"
      aria-label={t('changesView.changesReadyToReview')}
    >
      <div class="flex items-center gap-2">
        <GitBranchIcon class="size-4 shrink-0 text-accent" />
        <span class="text-[12.5px] font-semibold text-ink">
          {t('changesView.changesReadyToReview')}
        </span>
        <span class="flex-1" />
        <Button
          variant="ghost"
          size="icon-xs"
          tooltip={t('changesView.dismiss')}
          onClick={() => props.onDismiss()}
        >
          <XIcon class="size-3 touch:size-6 shrink-0 pointer-events-none" />
        </Button>
      </div>
      <div class="flex items-center gap-2 font-mono text-[11px] text-ink-placeholder">
        <span>{t('changesView.fileCount', { count: props.fileCount })}</span>
        <DiffCounts additions={props.additions} deletions={props.deletions} />
      </div>
      <div class="flex flex-wrap gap-1.5">
        <Button
          variant="secondary"
          size="sm"
          class="gap-1.5"
          onClick={() => props.onReview()}
        >
          <RowsIcon class="size-3.5" />
          <span>{t('changesView.reviewChanges')}</span>
        </Button>
        <Show when={props.linkedUrl}>
          <Button
            variant="secondary"
            size="sm"
            class="gap-1.5"
            onClick={props.onViewPullRequest}
          >
            <GitPullRequestIcon class="size-3.5" />
            <span>
              <Show
                when={linkedNumber()}
                fallback={t('changesView.viewPullRequest')}
              >
                {(number) =>
                  t('prPage.pullRequestNumber', { number: number() })
                }
              </Show>
            </span>
          </Button>
        </Show>
      </div>
    </section>
  );
}
