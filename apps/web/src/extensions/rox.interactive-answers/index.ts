// rox.interactive-answers (B06), web module.
//
// The chat card is `render: "view"`: the host draws the server-decoded view
// of the `present` tool result with the core dynamic-UI renderer (the
// `chart` and `choice` widgets of crates/dynamic_ui) and wraps it in the card
// answer path, because the manifest declares an `answerSchema`. The module
// therefore holds no rendering code and no handler; the agent tool runs on
// the server (crates/extension_packages/src/interactive_answers).
//
// What this module adds is a diagnosis: a card can show but cannot send its
// answer once `sessions.write` is revoked.
//
// Rewritten, not ported, from the ideas of bb-plugin-genui 0.3.2 by ComicBit
// (Apache-2.0); see extensions/rox.interactive-answers/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
} from '@macro-inc/extension-sdk';
import manifestJson from './rox-extension.json';

// A JSON import types string fields as `string`; the build validator
// (crates/extension_manifest) checks the file itself.
const manifest = manifestJson as unknown as ExtensionManifest;

export default defineExtension(manifest, {
  handlers: {},
  async diagnose(host) {
    return host.permissions.has('sessions.write')
      ? []
      : [
          {
            code: 'permission_revoked',
            messageKey: 'error_permission_revoked',
          },
        ];
  },
});
