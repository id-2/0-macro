// Previous release (0.1.0) web entry of `rox.ext.linear`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { diagnoseLinear } from '../model';
import { LinearIssueCard, LinearSettingsPage } from '../views';
import manifest from './rox-extension.json';

async function openIssueCommand(host: Host): Promise<void> {
  host.ui.toast('action_open_issue');
}

async function onSessionUpdated(
  _host: Host,
  _event: HostEvent
): Promise<void> {}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    issueCard: LinearIssueCard as Handler,
    openIssueCommand,
    linearSettings: LinearSettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  diagnose: diagnoseLinear,
});
