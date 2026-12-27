import { TutorialCard, type TutorialId } from '@app/features/video-tutorials';
import { type TranslationKey, t } from '@app/lib/i18n';
import type { HotkeyToken } from '@core/hotkey/tokens';
import { TOKENS } from '@core/hotkey/tokens';
import { getActiveCommandByToken, runCommand } from '@core/hotkey/utils';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { Hotkey } from '@ui/components/Hotkey';
import { For, Show } from 'solid-js';
import { HomeWidgetFrame } from '../HomeWidgetFrame';

/** Global shortcuts; the keys shown are the ones the app has registered. */
const SHORTCUTS: { token: HotkeyToken; label: TranslationKey }[] = [
  { token: TOKENS.global.commandMenu, label: 'home.shortcutPalette' },
  { token: TOKENS.global.createCommand, label: 'home.shortcutCreate' },
  { token: TOKENS.global.createNewSplit, label: 'home.shortcutSplit' },
  { token: TOKENS.global.toggleSettings, label: 'home.shortcutSettings' },
  { token: TOKENS.global.undo, label: 'home.shortcutUndo' },
  { token: TOKENS.global.keyboardShortcuts, label: 'home.shortcutAll' },
];

const HOME_LESSONS: TutorialId[] = ['home', 'agents', 'databases'];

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
    <HomeWidgetFrame id="shortcuts">
      <Show
        when={!isTouchDevice()}
        fallback={
          <p class="px-2 py-2 text-sm text-ink-muted">
            {t('home.shortcutsTouch')}
          </p>
        }
      >
        <ul class="flex flex-col">
          <For each={SHORTCUTS}>
            {(item) => (
              <li>
                <button
                  type="button"
                  disabled={!runnableCommand(item.token)}
                  onClick={() => runShortcut(item.token)}
                  class="flex min-h-8 w-full items-center justify-between gap-2 rounded-lg px-2 py-1 text-left text-sm text-ink outline-none enabled:hover:bg-hover focus-visible:outline-2 focus-visible:outline-solid focus-visible:-outline-offset-2 focus-visible:outline-edge-focus disabled:text-ink-disabled"
                >
                  <span class="min-w-0 wrap-break-word">{t(item.label)}</span>
                  <Hotkey token={item.token} theme="subtle" />
                </button>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </HomeWidgetFrame>
  );
}

export function VideoLessonsWidget() {
  return (
    <HomeWidgetFrame id="video-lessons">
      <Show
        when={!isTouchDevice()}
        fallback={
          <p class="px-2 py-2 text-sm text-ink-muted">
            {t('home.videosTouch')}
          </p>
        }
      >
        <div class="flex flex-col gap-2">
          <For each={HOME_LESSONS}>
            {(id) => <TutorialCard tutorial={id} />}
          </For>
        </div>
      </Show>
    </HomeWidgetFrame>
  );
}
