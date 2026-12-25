// rox.interactive-answers (B06), web module.
//
// The chat card is `render: "view"`: the host draws the server-decoded view
// of the `present` tool result with the core dynamic-UI renderer (all safe
// declarative widgets of crates/ai/sessions/dynamic_ui) and wraps it in the
// card answer path, because the manifest declares an `answerSchema`. The
// module also contributes the exclusive `message-directive` slot handler
// (`renderMessageDirective`) built strictly from `@rox-one/extension-sdk/ui`.
//
// What this module diagnoses: a card can show but cannot send its answer once
// `sessions.write` is revoked.
//
// Rewritten, not ported, from the ideas of bb-plugin-genui 0.3.2 by ComicBit
// (Apache-2.0); see extensions/rox.interactive-answers/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
} from '@rox-one/extension-sdk';
import { MessageDirectiveView } from './directive';
import manifestJson from './rox-extension.json';

// A JSON import types string fields as `string`; the build validator
// (crates/extension_manifest) checks the file itself.
const manifest = manifestJson as unknown as ExtensionManifest;

export {
  type DirectiveProps,
  InteractiveChoiceWidget,
  InteractiveFormWidget,
  isSafeHttpsUrl,
  MessageDirectiveView,
  parseSafeDirective,
} from './directive';

export default defineExtension(manifest, {
  handlers: {
    renderMessageDirective: MessageDirectiveView,
  },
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
