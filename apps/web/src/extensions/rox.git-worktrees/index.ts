import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import { sharedWorktreeRegistry } from './model';
import manifest from './rox-extension.json';
import {
  GitWorktreesSettingsPage,
  WorktreePoolPanel,
  WorktreeResultCard,
} from './views';

const activeDisposers = new Set<Dispose>();
let activeProfileId: string | null = null;

export function activeListenerCount(): number {
  return activeDisposers.size;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    worktreeCard: WorktreeResultCard as never,
    worktreePoolPanel: WorktreePoolPanel,
    settingsPage: GitWorktreesSettingsPage,
  },
  activate(host: Host) {
    activeProfileId = host.context.profileId;
    sharedWorktreeRegistry.acquire(host.context.profileId, 'rox.git-worktrees');
    const dispose = host.permissions.onChange(() => {
      host.log.info('git_worktrees_permissions_changed');
    });
    activeDisposers.add(dispose);
  },
  deactivate(host: Host) {
    sharedWorktreeRegistry.release(
      activeProfileId ?? host.context.profileId,
      'rox.git-worktrees'
    );
    activeProfileId = null;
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
    if (!host.permissions.has('files.write')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'perm_files_write_reason',
      });
    }
    return problems;
  },
});
