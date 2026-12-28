import { t } from '@app/lib/i18n';
import { CanvasAssetPicker } from '@block-canvas/views/shared/asset-picker';
import {
  getMediaUrl,
  uploadStaticFile,
} from '@core/component/LexicalMarkdown/plugins/media/mediaPlugin';
import { isAccessiblePreviewItem, useItemPreview } from '@queries/preview';
import { Telemetry } from '@rox-one/observability';
import { Skeleton } from '@ui';
import { Match, Switch } from 'solid-js';
import type { BoardFiles } from '../primitives/create-board-editor';

function DocumentName(props: { documentId: string }) {
  const [preview] = useItemPreview(() => ({
    id: props.documentId,
    type: 'document',
  }));
  const name = () => {
    const item = preview();
    return isAccessiblePreviewItem(item) ? item.name : undefined;
  };
  return (
    <Switch fallback={t('markdownEditor.boardNoAccess')}>
      <Match when={preview().loading}>
        <Skeleton.Chip label={t('common.loading')} />
      </Match>
      <Match when={name()}>{(value) => <>{value()}</>}</Match>
    </Switch>
  );
}

/** Where a whiteboard's images and nested boards come from. */
export const BOARD_FILES: BoardFiles = {
  upload: (file) =>
    Telemetry.span('whiteboard.image.upload', async (span) => {
      span.setAttr('file.size', file.size);
      const id = await span.run(() => uploadStaticFile(file));
      if (id) span.setAttr('file.id', id);
      else span.error('image upload failed');
      return id;
    }),
  imageUrl: async (source, id) =>
    (await getMediaUrl({ type: source, id, url: '' })).unwrapOr(''),
  DocumentName,
  Picker: CanvasAssetPicker,
};
