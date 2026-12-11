import { registerHotkey } from '@core/hotkey/hotkeys';
import type { CommandSink } from './context/contracts';

/**
 * Package commands as palette-only hotkey commands in the `global` scope.
 * No key: v0.1 binds no default keys, and an `override` would eclipse core
 * commands. The host calls this under the package's Solid root, so root
 * disposal also disposes the registration.
 */
export const HOTKEY_COMMAND_SINK: CommandSink = {
  register(row) {
    const registration = registerHotkey({
      scopeId: 'global',
      description: row.title,
      keywords: [...row.keywords],
      registrationType: 'add',
      keyDownHandler: () => {
        row.run();
        return true;
      },
    });
    return () => registration.dispose();
  },
};
