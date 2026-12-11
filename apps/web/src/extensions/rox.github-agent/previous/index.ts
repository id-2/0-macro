// Previous release `0.1.0` web module of `rox.github-agent` (rollback target).

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { getAllowedRepos } from '../model';
import {
  clearGithubListeners,
  GithubItemsPanel,
  GithubSettingsPage,
  notifyGithubRefresh,
} from '../views';
import manifest from './rox-extension.json';

async function pickItem(host: Host): Promise<void> {
  await host.ui.open('github-items');
}

async function attachSelection(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  await host.ui.open('github-items', objects[0]);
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
  deactivate() {
    clearGithubListeners();
  },
  async diagnose(host: Host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (getAllowedRepos(host).length === 0) {
      problems.push({
        code: 'no_repos_allowed',
        messageKey: 'diag_no_repos_allowed',
      });
    }
    return problems;
  },
});
