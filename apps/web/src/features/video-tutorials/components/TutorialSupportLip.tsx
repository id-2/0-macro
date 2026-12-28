import { t } from '@app/lib/i18n';
import { Button } from '@ui';

/**
 * The strip under the video, on the dialog's own surface: a question about
 * the block, then a link to the person's support channel.
 */
export function TutorialSupportLip(props: {
  /** The block the video teaches, like "Rox CRM". */
  block: string;
  onSelect: () => void;
}) {
  return (
    <div class="-mt-1 flex min-h-10 shrink-0 flex-wrap items-center justify-center px-4 pb-1 text-center text-sm text-ink-muted">
      <span>{t('tutorials.supportQuestion', { block: props.block })}</span>
      <Button variant="link" size="sm" onClick={props.onSelect}>
        {t('tutorials.supportChannel')}
      </Button>
    </div>
  );
}
