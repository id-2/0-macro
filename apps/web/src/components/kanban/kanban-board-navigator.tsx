import { t } from '@app/lib/i18n';
import CaretLeftIcon from '@icon/system/regular/caret-left.svg';
import CaretRightIcon from '@icon/system/regular/caret-right.svg';
import { Button } from '@ui/components/Button';
import { Show } from 'solid-js';
import type { KanbanBoardPosition } from './kanban-board-position';

function hiddenCards(position: KanbanBoardPosition) {
  if (position.cardsBefore && position.cardsAfter)
    return t('tasksProjects.boardMoreBoth');
  if (position.cardsAfter) return t('tasksProjects.boardMoreRight');
  if (position.cardsBefore) return t('tasksProjects.boardMoreLeft');
  return undefined;
}

/** Says which lanes of a wide board are in view, and steps through them. */
export function KanbanBoardNavigator(props: {
  position: KanbanBoardPosition;
  onStep: (direction: -1 | 1) => void;
}) {
  const range = () => {
    const { first, last, total } = props.position;
    return first === last
      ? t('tasksProjects.boardColumnShown', { first, total })
      : t('tasksProjects.boardColumnsShown', { first, last, total });
  };
  return (
    <div class="flex h-8 shrink-0 items-center gap-1 px-4 text-xs text-ink-muted">
      {/* Kept focusable at either end, so the keyboard is not dropped. */}
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={t('tasksProjects.boardPreviousColumn')}
        tooltip={t('tasksProjects.boardPreviousColumn')}
        aria-disabled={props.position.first === 1}
        onClick={() => props.onStep(-1)}
      >
        <CaretLeftIcon class="size-3.5" />
      </Button>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={t('tasksProjects.boardNextColumn')}
        tooltip={t('tasksProjects.boardNextColumn')}
        aria-disabled={props.position.last === props.position.total}
        onClick={() => props.onStep(1)}
      >
        <CaretRightIcon class="size-3.5" />
      </Button>
      <span role="status" class="min-w-0 truncate pl-1 tabular-nums">
        {range()}
        <Show when={hiddenCards(props.position)}>
          {(hidden) => <span class="text-ink">{` · ${hidden()}`}</span>}
        </Show>
      </span>
    </div>
  );
}
