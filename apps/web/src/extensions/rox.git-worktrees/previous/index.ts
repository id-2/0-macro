import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@macro-inc/extension-sdk';
import { sharedWorktreeRegistry } from '../model';
import { GitWorktreesSettingsPage, WorktreeResultCard } from '../views';
import previousManifest from './rox-extension.json';

/** Version 0.1.0 release module for update/rollback verification. */
export default defineExtension(
  previousManifest as unknown as ExtensionManifest,
  {
    handlers: {
      worktreeCard: WorktreeResultCard as never,
      settingsPage: GitWorktreesSettingsPage,
    },
    activate(host: Host) {
      sharedWorktreeRegistry.acquire(
        host.context.profileId,
        'rox.git-worktrees'
      );
    },
    deactivate(host: Host) {
      sharedWorktreeRegistry.release(
        host.context.profileId,
        'rox.git-worktrees'
      );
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
