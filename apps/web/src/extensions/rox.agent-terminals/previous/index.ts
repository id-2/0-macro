import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@macro-inc/extension-sdk';
import { AgentTerminalsSettingsPage, TerminalTabsPanel } from '../views';
import previousManifest from './rox-extension.json';

/** Version 0.1.0 release module for update/rollback verification. */
export default defineExtension(
  previousManifest as unknown as ExtensionManifest,
  {
    handlers: {
      terminalTabsPanel: TerminalTabsPanel,
      settingsPage: AgentTerminalsSettingsPage,
      takeOverAction: async (host: Host) => {
        host.ui.toast('error_taken_over');
      },
      stopTerminalAction: async (host: Host) => {
        host.ui.toast('toast_stopped');
      },
    },
    async diagnose(host: Host) {
      return host.permissions.has('process.launch')
        ? []
        : [
            {
              code: 'permission_revoked',
              messageKey: 'perm_process_launch_reason',
            },
          ];
    },
  }
);
