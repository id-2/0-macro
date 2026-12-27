// Web module entry for `rox.scheduled-send`.

import {
  defineExtension,
  type ExtensionManifest,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { ScheduledQueuePanel, ScheduleSendMenuSlot } from './views';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    scheduleSendMenu: ScheduleSendMenuSlot,
    queuePanel: ScheduledQueuePanel,
  },
  activate() {},
  deactivate() {},
});
