import { runCreateAction } from '@app/features/command/Launcher';
import {
  enableRoxOverhaulSectionQuickBar,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import BookOpenIcon from '@icon/system/regular/book-open.svg';
import GearIcon from '@icon/system/regular/gear.svg';
import GitBranchIcon from '@icon/system/regular/git-branch.svg';
import GitPullRequestIcon from '@icon/system/regular/git-pull-request.svg';
import KanbanIcon from '@icon/system/regular/kanban.svg';
import ListChecksIcon from '@icon/system/regular/list-checks.svg';
import LockKeyIcon from '@icon/system/regular/lock-key.svg';
import NotePencilIcon from '@icon/system/regular/note-pencil.svg';
import PlusCircleIcon from '@icon/system/regular/plus-circle.svg';
import PulseIcon from '@icon/system/regular/pulse.svg';
import RobotIcon from '@icon/system/regular/robot.svg';
import SparkleIcon from '@icon/system/regular/sparkle.svg';
import StarIcon from '@icon/system/regular/star.svg';
import UsersIcon from '@icon/system/regular/users.svg';
import WarningCircleIcon from '@icon/system/regular/warning-circle.svg';
import { Popover } from '@kobalte/core/popover';
import { cn } from '@ui/utils/classname';
import { type Component, createMemo, createSignal, For, Show } from 'solid-js';
import {
  getAllTilesForSection,
  SECTION_QUICK_META,
} from './section-quick-registry';
import type {
  QuickActionHandlers,
  QuickActionKey,
  QuickActionTile,
  QuickActionTone,
  SectionQuickId,
} from './types';
import { useSectionQuickPrefs } from './use-section-quick-prefs';

type IconComponent = Component<{ class?: string }>;

const ICON_MAP: Record<string, IconComponent> = {
  'book-open': BookOpenIcon,
  'git-branch': GitBranchIcon,
  'git-pull-request': GitPullRequestIcon,
  kanban: KanbanIcon,
  'list-checks': ListChecksIcon,
  'lock-key': LockKeyIcon,
  'note-pencil': NotePencilIcon,
  'plus-circle': PlusCircleIcon,
  pulse: PulseIcon,
  robot: RobotIcon,
  star: StarIcon,
  users: UsersIcon,
  'warning-circle': WarningCircleIcon,
};

const TONE_CLASSES: Record<QuickActionTone, string> = {
  accent: 'bg-accent-bg text-accent-ink',
  success: 'bg-success-bg text-success-ink',
  warning: 'bg-warning-bg text-warning-ink',
  failure: 'bg-failure-bg text-failure-ink',
  neutral: 'bg-hover text-ink-muted',
};

/** Actions that work from any section. */
const SHARED_ACTIONS: QuickActionHandlers = {
  'new-task': () => runCreateAction('task'),
  compose: () => runCreateAction('email'),
};

export type SectionQuickBarProps = {
  sectionId: SectionQuickId;
  /** The section's own actions; a tile without a handler is not shown. */
  actions?: QuickActionHandlers;
  /** Which toggling actions are on; an action left out is not a toggle. */
  pressed?: Partial<Record<QuickActionKey, boolean>>;
  class?: string;
  compact?: boolean;
};

export function SectionQuickBar(props: SectionQuickBarProps) {
  const prefs = useSectionQuickPrefs();
  const [menuOpen, setMenuOpen] = createSignal(false);

  const flagEnabled = () => isFeatureEnabled(enableRoxOverhaulSectionQuickBar);
  const sectionEnabled = () => prefs.isSectionEnabled(props.sectionId);
  const handlerOf = (tile: QuickActionTile) =>
    props.actions?.[tile.actionKey] ?? SHARED_ACTIONS[tile.actionKey];
  const visibleTiles = createMemo(() =>
    prefs.getVisibleTiles(props.sectionId).filter(handlerOf)
  );
  const allTiles = createMemo(() =>
    getAllTilesForSection(props.sectionId).filter(handlerOf)
  );
  const enabledIds = createMemo(
    () => new Set(prefs.getSectionPrefs(props.sectionId).tileIds)
  );
  const meta = () => SECTION_QUICK_META[props.sectionId];

  return (
    <Show when={flagEnabled() && sectionEnabled() && allTiles().length > 0}>
      <section
        aria-label={`Быстрые действия: ${meta().label}`}
        data-section-quick-bar={props.sectionId}
        class={cn(
          // Sized by its own pane: a list beside an open item is far narrower
          // than the window.
          '@container/quick relative w-full min-w-0 px-3 pt-2.5 pb-1.5 sm:px-4',
          props.class
        )}
      >
        <div class="mb-2 flex items-center justify-between gap-2">
          <div class="flex min-w-0 items-center gap-2">
            <span class="truncate text-xs font-medium text-ink-muted">
              Быстрые действия
            </span>
          </div>

          <Popover
            open={menuOpen()}
            onOpenChange={setMenuOpen}
            placement="bottom-end"
            gutter={4}
          >
            <Popover.Trigger
              aria-label={`Настроить быстрые действия: ${meta().label}`}
              class="inline-flex size-6 shrink-0 items-center justify-center rounded-md text-ink-muted transition-colors hover:bg-hover hover:text-ink focus-visible:outline-2 focus-visible:outline-accent"
            >
              <GearIcon class="size-3.5" />
            </Popover.Trigger>
            <Popover.Portal>
              <Popover.Content
                aria-label="Настройка быстрых действий"
                class="menu-surface z-modal w-64 p-2.5 outline-none"
              >
                <div class="mb-2 flex items-center justify-between gap-2 border-b border-edge-muted pb-1.5">
                  <span class="text-xs font-semibold text-ink">
                    {meta().label}
                  </span>
                  <button
                    type="button"
                    onClick={() => {
                      prefs.resetSection(props.sectionId);
                      setMenuOpen(false);
                    }}
                    class="rounded-md px-1 text-xs text-ink-muted transition-colors hover:text-ink focus-visible:outline-2 focus-visible:outline-accent"
                  >
                    Сбросить
                  </button>
                </div>

                <div class="flex flex-col gap-1">
                  <For each={allTiles()}>
                    {(tile) => (
                      <label class="flex items-center gap-2 rounded-lg px-2 py-1.5 text-xs text-ink transition-colors hover:bg-hover">
                        <input
                          type="checkbox"
                          checked={enabledIds().has(tile.id)}
                          onChange={() =>
                            prefs.toggleTile(props.sectionId, tile.id)
                          }
                          class="size-3.5 rounded border-edge-muted accent-accent"
                        />
                        <span class="min-w-0">{tile.title}</span>
                      </label>
                    )}
                  </For>
                </div>

                <div class="mt-2 border-t border-edge-muted pt-1.5">
                  <button
                    type="button"
                    onClick={() => {
                      prefs.setSectionEnabled(props.sectionId, false);
                      setMenuOpen(false);
                    }}
                    class="w-full rounded-lg px-2 py-1.5 text-left text-xs text-ink-muted transition-colors hover:bg-hover hover:text-ink"
                  >
                    Скрыть панель в этом разделе
                  </button>
                </div>
              </Popover.Content>
            </Popover.Portal>
          </Popover>
        </div>

        {/* A narrow pane swipes its tiles on touch. A mouse cannot, so there
            they wrap instead of leaving the last one cut off. */}
        <div
          class={cn(
            'flex snap-x snap-mandatory gap-2 overflow-x-auto pb-1 not-touch:flex-wrap not-touch:overflow-visible not-touch:pb-0 @md/quick:grid @md/quick:grid-cols-2 @md/quick:overflow-visible @md/quick:pb-0 @4xl/quick:grid-cols-4'
          )}
        >
          <For each={visibleTiles()}>
            {(tile) => {
              const Icon = ICON_MAP[tile.icon] ?? SparkleIcon;
              return (
                <button
                  type="button"
                  data-quick-tile={tile.id}
                  aria-label={tile.title}
                  aria-description={tile.description}
                  aria-pressed={props.pressed?.[tile.actionKey]}
                  onClick={() => handlerOf(tile)?.()}
                  class={cn(
                    'group flex shrink-0 snap-start items-start gap-2.5 rounded-xl border border-edge-muted bg-panel text-left transition-colors hover:bg-hover focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent ',
                    props.compact
                      ? 'w-[200px] px-2.5 py-2'
                      : 'w-[224px] px-3 py-2.5',
                    'not-touch:w-auto not-touch:min-w-44 not-touch:flex-1 @md/quick:w-auto @md/quick:min-w-0 @md/quick:shrink',
                    props.pressed?.[tile.actionKey] && 'bg-selected'
                  )}
                >
                  <span
                    aria-hidden="true"
                    class={cn(
                      'flex shrink-0 items-center justify-center rounded-lg',
                      props.compact ? 'size-7' : 'size-8',
                      TONE_CLASSES[tile.tone]
                    )}
                  >
                    <Icon class={props.compact ? 'size-3.5' : 'size-4'} />
                  </span>
                  <span class="min-w-0 flex-1 self-center">
                    <span class="block text-xs font-medium text-ink">
                      {tile.title}
                    </span>
                    <Show when={!props.compact}>
                      <span class="mt-0.5 block text-xs leading-snug text-ink-muted">
                        {tile.description}
                      </span>
                    </Show>
                  </span>
                </button>
              );
            }}
          </For>
        </div>
      </section>
    </Show>
  );
}
