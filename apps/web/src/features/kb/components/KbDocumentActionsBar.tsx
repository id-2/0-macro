import { t } from '@app/lib/i18n';
import ArrowSquareOutIcon from '@icon/system/regular/arrow-square-out.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import type { KbRecordDetail } from '@service-storage/generated/schemas/kbRecordDetail';
import { Button } from '@ui';
import { Show } from 'solid-js';
import { useKb } from '../context/KbContext';

/**
 * Opens a record's document and puts it on a board. A file the library itself
 * stores (`uploaded`) is not a document the rest of the app can open.
 */
export function KbDocumentActionsBar(props: { record: KbRecordDetail }) {
  const kb = useKb();
  const document = () => ({
    id: props.record.id,
    name: props.record.name,
    fileType: props.record.fileType,
  });
  return (
    <Show when={props.record.uploaded === false && kb.documentActions}>
      {(actions) => (
        <div class="flex flex-wrap items-center gap-2 border-b border-edge-muted px-3 py-2">
          <Button
            size="xs"
            variant="secondary"
            data-testid="kb-open-document"
            onClick={() => actions().open(document())}
          >
            <ArrowSquareOutIcon class="size-3.5" />
            <span>{t('kb.actionOpenDocument')}</span>
          </Button>
          <Button
            size="xs"
            variant="secondary"
            data-testid="kb-add-to-board"
            onClick={() => actions().addToBoard(document())}
          >
            <PlusIcon class="size-3.5" />
            <span>{t('kb.actionAddToBoard')}</span>
          </Button>
        </div>
      )}
    </Show>
  );
}
