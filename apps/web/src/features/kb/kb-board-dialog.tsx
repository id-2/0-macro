import { t } from '@app/lib/i18n';
import { isMobile } from '@core/mobile/isMobile';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { lazy } from '@core/util/lazy';
import { Button, cn, Dialog, Skeleton } from '@ui';
import { ErrorBoundary, Suspense } from 'solid-js';
import type { KbDocument } from './context/KbContext';

const BoardPicker = lazy(async () => ({
  default: (await import('@block-canvas/views/shared/asset-picker'))
    .CanvasAssetPicker,
}));

/** Asks which board a record's document goes on. */
export function KbBoardDialog(props: {
  document: KbDocument | undefined;
  onPick: (document: KbDocument, boardId: string) => void;
  onClose: () => void;
}) {
  return (
    <Dialog
      open={!!props.document}
      onOpenChange={(open) => {
        if (!open) props.onClose();
      }}
      class={isMobile() ? undefined : 'w-128'}
    >
      <div
        class={cn(
          'flex min-h-0 flex-col gap-2 pt-4',
          isMobile() ? 'h-[60dvh]' : 'h-[min(70dvh,28rem)]'
        )}
        data-testid="kb-board-dialog"
      >
        <Dialog.Title class="px-4 text-sm font-semibold text-ink">
          {t('kb.boardPickerTitle')}
        </Dialog.Title>
        <div class="min-h-0 flex-1 text-sm">
          <ErrorBoundary
            fallback={(_, reset) => (
              <div class="p-4">
                <p class="pb-2 text-ink-muted">{t('kb.boardPickerError')}</p>
                <Button size="sm" variant="secondary" onClick={reset}>
                  {t('kb.retry')}
                </Button>
              </div>
            )}
          >
            <Suspense
              fallback={
                <Skeleton.List
                  label={t('common.loading')}
                  count={6}
                  class="p-1"
                />
              }
            >
              <BoardPicker
                mode="board"
                touch={isTouchDevice()}
                onSelect={(board) => {
                  if (props.document) props.onPick(props.document, board.id);
                }}
                onClose={props.onClose}
              />
            </Suspense>
          </ErrorBoundary>
        </div>
      </div>
    </Dialog>
  );
}
