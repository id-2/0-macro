import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { sharedWorktreeRegistry } from '../rox.git-worktrees/model';
import { parseGitLabMrUrl } from './model';
import manifest from './rox-extension.json';
import { GitLabMrPanel, GitLabSettingsPage } from './views';

const activeDisposers = new Set<Dispose>();
let activeProfileId: string | null = null;

export function activeListenerCount(): number {
  return activeDisposers.size;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    gitlabMrPanel: GitLabMrPanel,
    settingsPage: GitLabSettingsPage,
    openMergeRequestAction: async (host: Host, objects: ObjectRef[]) => {
      const target = objects[0];
      if (!target) return;
      if (!host.permissions.has('network.connect')) {
        host.ui.toast('perm_network_connect_reason');
        return;
      }
      const parsed = parseGitLabMrUrl(target.title);
      const hosts = (
        host.settings.get<string[]>('hosts') ?? ['gitlab.com']
      ).map((h) => h.toLowerCase());
      if (parsed && !hosts.includes(parsed.host)) {
        host.ui.toast('error_host_not_configured', { host: parsed.host });
        return;
      }
      await host.ui.open('gitlab-mr', target);
    },
    startSessionInWorktreeAction: async (host: Host, objects: ObjectRef[]) => {
      const target = objects[0];
      if (!target) return;
      // Uses the SINGLE shared worktree provider without registering a second one.
      if (sharedWorktreeRegistry.providerCount(host.context.profileId) !== 1) {
        host.ui.toast('error_worktree_unavailable');
        return;
      }
      await host.ui.open('gitlab-mr', target);
    },
  },
  activate(host: Host) {
    activeProfileId = host.context.profileId;
    // Acquires a ref-counted hold on the SINGLE shared worktree provider with D06.
    sharedWorktreeRegistry.acquire(
      host.context.profileId,
      'rox.gitlab-merge-requests'
    );
    const dispose = host.permissions.onChange(() => {
      host.log.info('gitlab_permissions_changed');
    });
    activeDisposers.add(dispose);
  },
  deactivate(host: Host) {
    sharedWorktreeRegistry.release(
      activeProfileId ?? host.context.profileId,
      'rox.gitlab-merge-requests'
    );
    activeProfileId = null;
    for (const dispose of activeDisposers) {
      dispose();
    }
    activeDisposers.clear();
  },
  async diagnose(host: Host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('network.connect')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'perm_network_connect_reason',
      });
    }
    if (!host.permissions.has('secrets.use')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'perm_secrets_use_reason',
      });
    }
    return problems;
  },
});
