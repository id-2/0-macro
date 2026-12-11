// Web module of `rox.github-agent` 0.1.1 (current release).
// Adapted from bb `plugins/github` (MIT); notices in `extensions/rox.github-agent/NOTICE`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { getAllowedRepos } from './model';
import manifest from './rox-extension.json';
import {
  clearGithubListeners,
  GithubItemsPanel,
  GithubSettingsPage,
  notifyGithubRefresh,
} from './views';

async function pickItem(host: Host): Promise<void> {
  await host.ui.open('github-items');
}

async function attachSelection(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  const target = objects[0];
  await host.ui.open('github-items', target);
}

async function onSessionUpdated(): Promise<void> {
  notifyGithubRefresh();
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    githubItemsPanel: GithubItemsPanel,
    attachSelection: attachSelection as Handler,
    pickItem,
    settingsPage: GithubSettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate() {},
  deactivate() {
    clearGithubListeners();
  },
  async diagnose(host: Host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (
      !host.permissions.has('sessions.read') ||
      !host.permissions.has('sessions.start')
    ) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'error_permission_denied',
      });
    }
    if (
      !host.permissions.has('connections.use') ||
      !host.permissions.has('network.connect')
    ) {
      problems.push({
        code: 'github_not_linked',
        messageKey: 'diag_connection_missing',
      });
    }
    if (getAllowedRepos(host).length === 0) {
      problems.push({
        code: 'no_repos_allowed',
        messageKey: 'diag_no_repos_allowed',
      });
    }
    return problems;
  },
});
