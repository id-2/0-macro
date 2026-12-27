import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import CopyIcon from '@icon/system/regular/copy.svg';
import { CopyButton } from '@ui';

/** Copies a revision's full SHA-256 digest; the row beside it shows a short one. */
export function CopyDigestButton(props: { digest: string }) {
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(props.digest);
    } catch {
      toast.failure(t('prPage.copyFailed'));
      return false;
    }
  };

  return (
    <CopyButton
      variant="ghost"
      size="icon-xs"
      icon={<CopyIcon class="size-3.5" />}
      aria-label={t('skills.copyDigestLabel')}
      tooltip={t('skills.copyDigestLabel')}
      onClick={copy}
    />
  );
}
