import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Host,
  type ObjectRef,
} from '@rox-one/extension-sdk';
import { sharedTerminalStore, type TerminalStreamStore } from './model';
import manifest from './rox-extension.json';
import { AgentTerminalsSettingsPage, TerminalTabsPanel } from './views';

const store = sharedTerminalStore;
const activeDisposers = new Set<Dispose>();

export function streamStore(): TerminalStreamStore {
  return store;
}

export function activeListenerCount(): number {
  return activeDisposers.size;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    terminalTabsPanel: TerminalTabsPanel,
    settingsPage: AgentTerminalsSettingsPage,
    takeOverAction: async (host: Host, objects: ObjectRef[]) => {
      const target = objects[0];
      if (!target) return;
      const taken = store.takeOver(host.context.profileId, target.id);
      if (taken === null) {
        host.ui.toast('error_not_found');
        return;
      }
      host.ui.toast('error_taken_over');
    },
    stopTerminalAction: async (host: Host, objects: ObjectRef[]) => {
      const target = objects[0];
      if (!target) return;
      const stopped = store.stop(host.context.profileId, target.id);
      if (stopped === null) {
        host.ui.toast('error_not_found');
        return;
      }
      host.ui.toast('toast_stopped');
    },
  },
  activate(host: Host) {
    const dispose = host.permissions.onChange(() => {
      host.log.info('agent_terminals_permissions_changed');
    });
    activeDisposers.add(dispose);
  },
  deactivate() {
    store.clear();
    for (const dispose of activeDisposers) {
      dispose();
    }
    activeDisposers.clear();
  },
  async diagnose(host: Host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('process.launch')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'perm_process_launch_reason',
      });
    }
    return problems;
  },
});
