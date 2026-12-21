import type { WorkerExtensionDefinition } from '@rox-one/extension-sdk';

export const themeCheckWorker: WorkerExtensionDefinition = {
  commands: {
    openThemeCheck: (host) => host.ui.open('theme-check'),
  },
};
