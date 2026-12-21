import { runCreateAction } from '@app/features/command/Launcher';
import { globalSplitManager } from '@app/signal/splitLayout';
import { navigateToSidebarView } from '@components/app/app-sidebar/sidebar';
import {
  enableRoxOverhaulSectionQuickBar,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import AtIcon from '@icon/system/regular/at.svg';
import BellIcon from '@icon/system/regular/bell.svg';
import BookOpenIcon from '@icon/system/regular/book-open.svg';
import BuildingsIcon from '@icon/system/regular/buildings.svg';
import CalendarCheckIcon from '@icon/system/regular/calendar-check.svg';
import CalendarPlusIcon from '@icon/system/regular/calendar-plus.svg';
import ChartBarIcon from '@icon/system/regular/chart-bar.svg';
import ChatCircleIcon from '@icon/system/regular/chat-circle.svg';
import ChatsCircleIcon from '@icon/system/regular/chats-circle.svg';
import CheckSquareIcon from '@icon/system/regular/check-square.svg';
import ChecksIcon from '@icon/system/regular/checks.svg';
import ClockIcon from '@icon/system/regular/clock.svg';
import DatabaseIcon from '@icon/system/regular/database.svg';
import EnvelopeOpenIcon from '@icon/system/regular/envelope-open.svg';
import FilePlusIcon from '@icon/system/regular/file-plus.svg';
import FileTextIcon from '@icon/system/regular/file-text.svg';
import FolderPlusIcon from '@icon/system/regular/folder-plus.svg';
import GearIcon from '@icon/system/regular/gear.svg';
import GitBranchIcon from '@icon/system/regular/git-branch.svg';
import GitPullRequestIcon from '@icon/system/regular/git-pull-request.svg';
import HashIcon from '@icon/system/regular/hash.svg';
import KanbanIcon from '@icon/system/regular/kanban.svg';
import KeyIcon from '@icon/system/regular/key.svg';
import LightningIcon from '@icon/system/regular/lightning.svg';
import LinkIcon from '@icon/system/regular/link.svg';
import ListChecksIcon from '@icon/system/regular/list-checks.svg';
import LockKeyIcon from '@icon/system/regular/lock-key.svg';
import MagnifyingGlassIcon from '@icon/system/regular/magnifying-glass.svg';
import MicrophoneIcon from '@icon/system/regular/microphone.svg';
import NotePencilIcon from '@icon/system/regular/note-pencil.svg';
import PhoneCallIcon from '@icon/system/regular/phone-call.svg';
import PlayIcon from '@icon/system/regular/play.svg';
import PlugIcon from '@icon/system/regular/plug.svg';
import PlugsConnectedIcon from '@icon/system/regular/plugs-connected.svg';
import PlusCircleIcon from '@icon/system/regular/plus-circle.svg';
import PulseIcon from '@icon/system/regular/pulse.svg';
import RobotIcon from '@icon/system/regular/robot.svg';
import ShieldCheckIcon from '@icon/system/regular/shield-check.svg';
import SparkleIcon from '@icon/system/regular/sparkle.svg';
import StackIcon from '@icon/system/regular/stack.svg';
import StarIcon from '@icon/system/regular/star.svg';
import TableIcon from '@icon/system/regular/table.svg';
import UploadIcon from '@icon/system/regular/upload.svg';
import UserPlusIcon from '@icon/system/regular/user-plus.svg';
import UsersIcon from '@icon/system/regular/users.svg';
import VideoCameraIcon from '@icon/system/regular/video-camera.svg';
import WarningIcon from '@icon/system/regular/warning.svg';
import WarningCircleIcon from '@icon/system/regular/warning-circle.svg';
import { cn } from '@ui/utils/classname';
import { type Component, createMemo, createSignal, For, Show } from 'solid-js';
import {
  getAllTilesForSection,
  SECTION_QUICK_META,
} from './section-quick-registry';
import type { QuickActionTile, QuickActionTone, SectionQuickId } from './types';
import { useSectionQuickPrefs } from './use-section-quick-prefs';

type IconComponent = Component<{ class?: string }>;

const ICON_MAP: Record<string, IconComponent> = {
  at: AtIcon,
  bell: BellIcon,
  'book-open': BookOpenIcon,
  buildings: BuildingsIcon,
  'calendar-check': CalendarCheckIcon,
  'calendar-plus': CalendarPlusIcon,
  'chart-bar': ChartBarIcon,
  'chat-circle': ChatCircleIcon,
  'chats-circle': ChatsCircleIcon,
  'check-square': CheckSquareIcon,
  checks: ChecksIcon,
  clock: ClockIcon,
  database: DatabaseIcon,
  'envelope-open': EnvelopeOpenIcon,
  'file-plus': FilePlusIcon,
  'file-text': FileTextIcon,
  'folder-plus': FolderPlusIcon,
  gear: GearIcon,
  'git-branch': GitBranchIcon,
  'git-pull-request': GitPullRequestIcon,
  hash: HashIcon,
  kanban: KanbanIcon,
  key: KeyIcon,
  lightning: LightningIcon,
  link: LinkIcon,
  'list-checks': ListChecksIcon,
  'lock-key': LockKeyIcon,
  'magnifying-glass': MagnifyingGlassIcon,
  microphone: MicrophoneIcon,
  'note-pencil': NotePencilIcon,
  'phone-call': PhoneCallIcon,
  play: PlayIcon,
  plug: PlugIcon,
  'plugs-connected': PlugsConnectedIcon,
  'plus-circle': PlusCircleIcon,
  pulse: PulseIcon,
  robot: RobotIcon,
  'shield-check': ShieldCheckIcon,
  sparkle: SparkleIcon,
  stack: StackIcon,
  star: StarIcon,
  table: TableIcon,
  upload: UploadIcon,
  'user-plus': UserPlusIcon,
  users: UsersIcon,
  'video-camera': VideoCameraIcon,
  warning: WarningIcon,
  'warning-circle': WarningCircleIcon,
};

const TONE_CLASSES: Record<QuickActionTone, string> = {
  accent: 'bg-accent/12 text-accent',
  success: 'bg-emerald-500/12 text-emerald-600 dark:text-emerald-400',
  warning: 'bg-amber-500/12 text-amber-600 dark:text-amber-400',
  failure: 'bg-rose-500/12 text-rose-600 dark:text-rose-400',
  neutral: 'bg-ink/8 text-ink-muted',
};

export type SectionQuickBarProps = {
  sectionId: SectionQuickId;
  onAction?: (tile: QuickActionTile) => void;
  class?: string;
  compact?: boolean;
};

export function SectionQuickBar(props: SectionQuickBarProps) {
  const prefs = useSectionQuickPrefs();
  const [menuOpen, setMenuOpen] = createSignal(false);

  const flagEnabled = () => isFeatureEnabled(enableRoxOverhaulSectionQuickBar);
  const sectionEnabled = () => prefs.isSectionEnabled(props.sectionId);
  const visibleTiles = createMemo(() => prefs.getVisibleTiles(props.sectionId));
  const allTiles = createMemo(() => getAllTilesForSection(props.sectionId));
  const enabledIds = createMemo(
    () => new Set(prefs.getSectionPrefs(props.sectionId).tileIds)
  );
  const meta = () => SECTION_QUICK_META[props.sectionId];

  const dispatchDefaultAction = (tile: QuickActionTile) => {
    const key = tile.actionKey;
    if (!key) return;
    try {
      const splitManager = globalSplitManager();
      const openView = (viewId: string) => {
        if (!splitManager) return;
        navigateToSidebarView({
          viewId,
          shiftKey: false,
          openWithSplit: splitManager.openWithSplit,
          referredFrom: 'sidebar',
        });
      };
      switch (key) {
        case 'new-task':
          runCreateAction('task');
          return;
        case 'new-doc':
        case 'upload':
          runCreateAction('document');
          return;
        case 'new-channel':
        case 'new-dm':
          runCreateAction('channel');
          return;
        case 'new-meeting':
          runCreateAction('call');
          return;
        case 'ask-rox':
        case 'ai-summary':
        case 'ai-triage':
        case 'ai-digest':
          openView('agents');
          return;
        case 'new-event':
        case 'find-slot':
        case 'booking-link':
        case 'go-today':
          openView('calendar');
          return;
        case 'search-messages':
          window.dispatchEvent(
            new KeyboardEvent('keydown', { key: 'k', metaKey: true })
          );
          return;
        default:
          return;
      }
    } catch {
      // Safe no-op when rendered outside app providers (e.g. isolated tests).
    }
  };

  const handleTileClick = (tile: QuickActionTile) => {
    if (props.onAction) {
      props.onAction(tile);
      return;
    }
    dispatchDefaultAction(tile);
  };

  return (
    <Show when={flagEnabled() && sectionEnabled() && visibleTiles().length > 0}>
      <section
        aria-label={`Быстрые действия: ${meta().label}`}
        data-section-quick-bar={props.sectionId}
        class={cn(
          'relative w-full min-w-0 px-3 pt-2.5 pb-1.5 sm:px-4',
          props.class
        )}
      >
        <div class="mb-2 flex items-center justify-between gap-2">
          <div class="flex min-w-0 items-center gap-2">
            <span class="truncate text-xs font-medium tracking-wide text-ink-muted">
              Быстрые действия
            </span>
          </div>

          <div class="relative shrink-0">
            <button
              type="button"
              aria-label={`Настроить быстрые действия: ${meta().label}`}
              aria-expanded={menuOpen()}
              onClick={() => setMenuOpen((prev) => !prev)}
              class="inline-flex size-6 items-center justify-center rounded-md text-ink-muted transition-colors hover:bg-ink/8 hover:text-ink focus-visible:outline-2 focus-visible:outline-accent"
            >
              <GearIcon class="size-3.5" />
            </button>

            <Show when={menuOpen()}>
              <div
                role="dialog"
                aria-label="Настройка быстрых действий"
                class="absolute right-0 top-7 z-30 w-64 rounded-xl border border-edge-muted bg-panel p-2.5 shadow-lg"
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
                    class="text-[11px] text-ink-muted transition-colors hover:text-ink"
                  >
                    Сбросить
                  </button>
                </div>

                <div class="flex flex-col gap-1">
                  <For each={allTiles()}>
                    {(tile) => (
                      <label class="flex cursor-pointer items-center gap-2 rounded-lg px-2 py-1.5 text-xs text-ink transition-colors hover:bg-ink/5">
                        <input
                          type="checkbox"
                          checked={enabledIds().has(tile.id)}
                          onChange={() =>
                            prefs.toggleTile(props.sectionId, tile.id)
                          }
                          class="size-3.5 rounded border-edge-muted accent-accent"
                        />
                        <span class="truncate">{tile.title}</span>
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
                    class="w-full rounded-lg px-2 py-1.5 text-left text-xs text-ink-muted transition-colors hover:bg-ink/5 hover:text-ink"
                  >
                    Скрыть панель в этом разделе
                  </button>
                </div>
              </div>
            </Show>
          </div>
        </div>

        <div
          class={cn(
            'flex snap-x snap-mandatory gap-2 overflow-x-auto pb-1 sm:grid sm:grid-cols-2 sm:overflow-visible sm:pb-0 lg:grid-cols-4'
          )}
        >
          <For each={visibleTiles()}>
            {(tile) => {
              const Icon = ICON_MAP[tile.icon] ?? SparkleIcon;
              return (
                <button
                  type="button"
                  data-quick-tile={tile.id}
                  onClick={() => handleTileClick(tile)}
                  class={cn(
                    'group flex shrink-0 snap-start items-center gap-2.5 rounded-xl border border-edge-muted bg-panel text-left transition-colors hover:border-ink/20 hover:bg-ink/[0.03] focus-visible:outline-2 focus-visible:outline-accent sm:w-auto sm:shrink',
                    props.compact
                      ? 'w-[200px] px-2.5 py-2'
                      : 'w-[224px] px-3 py-2.5'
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
                  <span class="min-w-0 flex-1">
                    <span class="block truncate text-xs font-medium text-ink">
                      {tile.title}
                    </span>
                    <Show when={!props.compact}>
                      <span class="block truncate text-[11px] text-ink-muted">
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
