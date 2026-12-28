import { t } from '@app/lib/i18n';
import { sendCardToBoard } from '@block-canvas/primitives/pending-cards';
import { useSplitLayout } from '@components/app/split-layout/layout';
import {
  AppView,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';
import { toast } from '@core/component/Toast/Toast';
import {
  fileTypeToBlockName,
  resolveBlockAlias,
} from '@core/constant/allBlocks';
import { useLocation } from '@solidjs/router';
import { createMemo, createSignal } from 'solid-js';
import type { KbDocument, KbInitialParams } from './context/KbContext';
import { KbBoardDialog } from './kb-board-dialog';
import { KbViewSkeleton } from './kb-view-skeleton';
import { KbView } from './views/KbView';

export const KbRouteView = withAuth<KbInitialParams>((props) => {
  const location = useLocation();
  const initial = createMemo<KbInitialParams>(() => {
    const params = new URLSearchParams(location.search);
    return {
      recordId: props.recordId ?? params.get('record') ?? undefined,
      databaseId: props.databaseId ?? params.get('database') ?? undefined,
      groupId: props.groupId ?? params.get('group') ?? undefined,
      smartGroupId: props.smartGroupId ?? params.get('smartGroup') ?? undefined,
    };
  });

  const { openWithSplit } = useSplitLayout();
  const [forBoard, setForBoard] = createSignal<KbDocument>();
  const addToBoard = (document: KbDocument, boardId: string) => {
    setForBoard(undefined);
    sendCardToBoard(boardId, document, () =>
      toast.failure(t('kb.boardNotOpened'))
    );
    openWithSplit({ type: 'canvas', id: boardId }, { activate: true });
  };

  return (
    <AppView id="kb">
      <KbView
        initial={initial()}
        documentActions={{
          open: ({ id, fileType }) =>
            openWithSplit(
              { type: resolveBlockAlias(fileTypeToBlockName(fileType)), id },
              { activate: true }
            ),
          addToBoard: setForBoard,
        }}
      />
      <KbBoardDialog
        document={forBoard()}
        onPick={addToBoard}
        onClose={() => setForBoard(undefined)}
      />
    </AppView>
  );
}, KbViewSkeleton);
