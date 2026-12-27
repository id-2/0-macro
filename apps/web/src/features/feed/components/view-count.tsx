import { t } from '@app/lib/i18n';
import EyeIcon from '@icon/system/regular/eye.svg';
import { compactCount } from '../core/format';

/** How many people opened a post: quiet, and read out in full. */
export function ViewCount(props: { count: number }) {
  return (
    <span class="inline-flex shrink-0 items-center gap-1 text-[11px] tabular-nums text-ink-extra-muted">
      <EyeIcon class="size-3" aria-hidden="true" />
      <span aria-hidden="true">{compactCount(props.count)}</span>
      <span class="sr-only">{t('feed.views', { count: props.count })}</span>
    </span>
  );
}
