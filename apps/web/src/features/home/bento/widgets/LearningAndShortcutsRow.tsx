import { TutorialCard, type TutorialId } from '@app/features/video-tutorials';
import type { HotkeyToken } from '@core/hotkey/tokens';
import { TOKENS } from '@core/hotkey/tokens';
import { getActiveCommandByToken, runCommand } from '@core/hotkey/utils';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { Hotkey } from '@ui/components/Hotkey';
import { For, Show } from 'solid-js';

type ShortcutItem = {
  token: HotkeyToken;
  label: string;
};

/** Global shortcuts; the keys shown are the ones the app has registered. */
export const SHORTCUT_ITEMS: ShortcutItem[] = [
  { token: TOKENS.global.commandMenu, label: 'Палитра команд' },
  { token: TOKENS.global.createCommand, label: 'Создать' },
  { token: TOKENS.global.createNewSplit, label: 'Новая панель' },
  { token: TOKENS.global.toggleSettings, label: 'Настройки' },
  { token: TOKENS.global.undo, label: 'Отменить действие' },
  { token: TOKENS.global.keyboardShortcuts, label: 'Все шорткаты' },
];

/** The shortcut's command, while pressing its keys would run it. */
function runnableCommand(token: HotkeyToken) {
  const command = getActiveCommandByToken(token);
  return command && (command.condition?.() ?? true) ? command : undefined;
}

function runShortcut(token: HotkeyToken) {
  const command = runnableCommand(token);
  if (command) runCommand(command);
}

export function ShortcutsWidget() {
  return (
    <section
      data-testid="shortcuts-widget"
      class="flex h-full flex-col rounded-xl border border-edge-muted/70 bg-surface p-3"
    >
      <h2 class="mb-2 text-[12px] font-semibold tracking-tight text-ink">
        Шорткаты
      </h2>
      <Show
        when={!isTouchDevice()}
        fallback={
          <div class="py-2 text-[11px] text-ink-extra-muted">
            Шорткаты работают на компьютере
          </div>
        }
      >
        <div class="grid grid-cols-2 gap-x-3 gap-y-1.5">
          <For each={SHORTCUT_ITEMS}>
            {(item) => (
              <button
                type="button"
                disabled={!runnableCommand(item.token)}
                onClick={() => runShortcut(item.token)}
                class="flex items-center justify-between gap-1.5 rounded-md px-1 py-0.5 text-left transition-colors hover:bg-hover/50 focus-visible:outline-2 focus-visible:outline-accent disabled:opacity-50"
              >
                <span class="truncate text-[10px] text-ink-muted">
                  {item.label}
                </span>
                <Hotkey token={item.token} theme="subtle" />
              </button>
            )}
          </For>
        </div>
      </Show>
    </section>
  );
}

const HOME_LESSONS: TutorialId[] = ['home', 'agents', 'databases'];

export function VideoLessonsWidget() {
  return (
    <section
      data-testid="video-lessons-widget"
      class="flex h-full flex-col rounded-xl border border-edge-muted/70 bg-surface p-3"
    >
      <h2 class="mb-2 text-[12px] font-semibold tracking-tight text-ink">
        Видеоуроки
      </h2>
      <Show
        when={!isTouchDevice()}
        fallback={
          <div class="py-2 text-[11px] text-ink-extra-muted">
            Видеоуроки можно посмотреть на компьютере
          </div>
        }
      >
        <div class="flex flex-col gap-2">
          <For each={HOME_LESSONS}>
            {(id) => <TutorialCard tutorial={id} />}
          </For>
        </div>
      </Show>
    </section>
  );
}
