import type { ListDetailNavigationTarget } from '@app/components/list';
import { t } from '@app/lib/i18n';
import { createHotkeyGroup, registerHotkey } from '@core/hotkey/hotkeys';
import { TOKENS } from '@core/hotkey/tokens';
import { type Accessor, onCleanup } from 'solid-js';

export function useListNavigationHotkeys(options: {
  scopeId: string;
  enabled: Accessor<boolean>;
  navigation: ListDetailNavigationTarget;
  arrowKeys?: boolean;
}) {
  const group = createHotkeyGroup();

  registerHotkey({
    hotkey: options.arrowKeys ? ['j', 'arrowright'] : 'j',
    hotkeyToken: TOKENS.entity.step.end,
    scopeId: options.scopeId,
    description: () => t('tasksProjects.nextItem'),
    condition: () => options.enabled() && options.navigation.canNext(),
    keyDownHandler: () => {
      options.navigation.next();
      return true;
    },
    hide: true,
  }).withGroup(group);

  registerHotkey({
    hotkey: options.arrowKeys ? ['k', 'arrowleft'] : 'k',
    hotkeyToken: TOKENS.entity.step.start,
    scopeId: options.scopeId,
    description: () => t('tasksProjects.previousItem'),
    condition: () => options.enabled() && options.navigation.canPrevious(),
    keyDownHandler: () => {
      options.navigation.previous();
      return true;
    },
    hide: true,
  }).withGroup(group);

  onCleanup(() => group.dispose());
}
