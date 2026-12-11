import {
  defineExtension,
  type ExtensionManifest,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { sharedWorktreeRegistry } from '../../rox.git-worktrees/model';
import { GitLabMrPanel, GitLabSettingsPage } from '../views';
import previousManifest from './rox-extension.json';

/** Version 0.1.0 release module for update/rollback verification. */
export default defineExtension(
  previousManifest as unknown as ExtensionManifest,
  {
    handlers: {
      gitlabMrPanel: GitLabMrPanel,
      settingsPage: GitLabSettingsPage,
      openMergeRequestAction: async (host: Host, objects: ObjectRef[]) => {
        if (objects[0]) await host.ui.open('gitlab-mr', objects[0]);
      },
      startSessionInWorktreeAction: async (
        host: Host,
        objects: ObjectRef[]
      ) => {
        if (objects[0]) await host.ui.open('gitlab-mr', objects[0]);
      },
    },
    activate(host: Host) {
      sharedWorktreeRegistry.acquire(
        host.context.profileId,
        'rox.gitlab-merge-requests'
      );
    },
    deactivate(host: Host) {
      sharedWorktreeRegistry.release(
        host.context.profileId,
        'rox.gitlab-merge-requests'
      );
    },
    async diagnose(host: Host) {
      return host.permissions.has('network.connect')
        ? []
        : [
            {
              code: 'permission_revoked',
              messageKey: 'perm_network_connect_reason',
            },
          ];
    },
  }
);
