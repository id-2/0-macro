import { t } from '@app/lib/i18n';
import { cn } from '@ui';
import { type DiffFileKind, statusLetter } from './model/diff-file';

const LABELS: Record<DiffFileKind, string> = {
  get added() {
    return t('prPage.fileAdded');
  },
  get modified() {
    return t('prPage.fileModified');
  },
  get deleted() {
    return t('prPage.fileDeleted');
  },
  get renamed() {
    return t('prPage.fileRenamed');
  },
};

/** The one-letter change status, coloured like the diff it describes. */
export function StatusLetter(props: { kind: DiffFileKind; class?: string }) {
  return (
    <span
      class={cn(
        'w-3 shrink-0 text-center text-xs font-medium',
        props.kind === 'added' && 'text-success',
        props.kind === 'modified' && 'text-blue',
        props.kind === 'deleted' && 'text-failure',
        props.kind === 'renamed' && 'text-violet',
        props.class
      )}
      aria-label={LABELS[props.kind]}
      title={LABELS[props.kind]}
    >
      {statusLetter(props.kind)}
    </span>
  );
}
