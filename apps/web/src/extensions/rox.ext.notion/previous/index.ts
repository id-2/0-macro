// Previous release (0.1.0) web entry of `rox.ext.notion`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { diagnoseNotion } from '../model';
import { NotionPageCard, NotionSettingsPage } from '../views';
import manifest from './rox-extension.json';

async function attachPageAction(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  if (objects.length === 0) return;
  host.ui.toast('action_attach_page');
}

async function attachPageCommand(host: Host): Promise<void> {
  host.ui.toast('action_attach_page');
}

async function onSessionUpdated(
  _host: Host,
  _event: HostEvent
): Promise<void> {}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    attachPageAction,
    attachPageCommand,
    pageCard: NotionPageCard as Handler,
    notionSettings: NotionSettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  diagnose: diagnoseNotion,
});
