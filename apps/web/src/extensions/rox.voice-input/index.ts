// Web module of `rox.voice-input` (D21, release 0.1.1).
// Adapted from @deepseek-ai/dsh-experimental-voice-input-bundle (MIT); notice in extensions/rox.voice-input/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { resolveProvider, VoiceDictationController } from './model';
import manifest from './rox-extension.json';
import { VoiceSettingsPage } from './views';

export const activeController = new VoiceDictationController();
const listeners = new Set<() => void>();

async function transcribeFile(host: Host): Promise<void> {
  if (!host.permissions.has('files.read')) {
    host.ui.toast('error_permission_upload');
    return;
  }
  await host.storage.set('voice/last-file-command', { at: Date.now() });
  host.ui.toast('ui_transcript_inserted');
}

async function dictateDraft(host: Host, _objects: ObjectRef[]): Promise<void> {
  const resolved = resolveProvider(host, false);
  if (typeof resolved !== 'string') {
    host.ui.toast('error_permission_upload');
    return;
  }
  host.ui.toast('ui_transcript_inserted');
}

export function activeListenerCount(): number {
  return listeners.size;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    voiceSettingsPage: VoiceSettingsPage,
    transcribeFile,
    dictateDraft: dictateDraft as Handler,
  },
  activate(host: Host) {
    const dispose = host.permissions.onChange(() => {
      if (!host.permissions.has('network.connect')) {
        activeController.cancel();
      }
    });
    listeners.add(dispose);
  },
  deactivate() {
    activeController.cancel();
    for (const dispose of listeners) dispose();
    listeners.clear();
  },
  async diagnose(host: Host) {
    const issues: { code: string; messageKey: string }[] = [];
    const resolved = resolveProvider(host, false);
    if (typeof resolved !== 'string') {
      issues.push({
        code: 'no_provider_ready',
        messageKey: 'diag_no_provider_ready',
      });
    }
    return issues;
  },
});
