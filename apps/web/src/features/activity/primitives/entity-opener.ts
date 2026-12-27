import { t } from '@app/lib/i18n';
import { useSplitNavigationHandler } from '@core/util/useSplitNavigationHandler';
import { type Accessor, createMemo, type JSX } from 'solid-js';
import type {
  ActivityContext,
  EntityDisplay,
  OpenEntityTarget,
} from '../context/activity-context';
import { entityTypeTitle } from '../core/entity-type-label';
import { type ActivityEntityType, toDisplayEntityType } from '../core/event';

export type EntityOpener = {
  display: EntityDisplay;
  /** Present only when the host handles opens. */
  handlers?: {
    onMouseDown: JSX.EventHandler<HTMLElement, MouseEvent>;
    onClick: JSX.EventHandler<HTMLElement, MouseEvent>;
  };
};

/**
 * The display with a name that always says something: an item that is gone or
 * not shared reads as its type and why, one without a name as "untitled".
 * An item that could not be read has no block, so nothing offers to open it.
 */
function explainedDisplay(
  display: EntityDisplay,
  entityType: Accessor<ActivityEntityType>
): EntityDisplay {
  const unavailable = () =>
    !display.isLoading() && display.isAvailable?.() === false;
  const blockOrFileType = () =>
    unavailable() ? null : display.blockOrFileType();
  return {
    ...display,
    blockOrFileType,
    name: () => {
      if (display.isLoading()) return display.name();
      const type = entityTypeTitle(entityType(), blockOrFileType());
      if (unavailable() && display.loadFailed?.()) {
        return t('activity.itemLoadFailed', { type });
      }
      if (unavailable()) return t('activity.itemUnavailable', { type });
      return display.name().trim() || t('activity.itemUntitled', { type });
    },
  };
}

/**
 * Resolves an entity's display and, when the host supplies `onOpen`, the
 * split-aware click handlers that hand it a target (shift-click asks for a
 * new split). Undefined for entity kinds the app cannot link to.
 */
export function createEntityOpener(
  context: Pick<ActivityContext, 'entityDisplay'>,
  entityId: Accessor<string>,
  entityType: Accessor<ActivityEntityType>,
  onOpen: ((target: OpenEntityTarget) => void) | undefined
): Accessor<EntityOpener | undefined> {
  return createMemo(() => {
    const type = toDisplayEntityType(entityType());
    if (!type) return undefined;
    const display = explainedDisplay(
      context.entityDisplay(entityId, () => type),
      entityType
    );
    if (!onOpen) return { display };
    const handlers = useSplitNavigationHandler<HTMLElement>((event) => {
      const projectId = display.nativeProjectId?.();
      const block = projectId ? 'initiative' : display.blockOrFileType();
      if (!block) return;
      onOpen({
        block,
        id: projectId ?? entityId(),
        params: display.linkParams(),
        newSplit: event.shiftKey,
      });
    });
    return { display, handlers };
  });
}
