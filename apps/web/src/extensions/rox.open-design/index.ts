// Web module of `rox.open-design`: the Open Design deck document provider.
// Edit core vendored from nexu-io/open-design (Apache-2.0); notice in
// extensions/rox.open-design/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
} from '@rox-one/extension-sdk';
import { DeckEditor } from './deck-editor';
import manifest from './rox-extension.json';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: { deckEditor: DeckEditor },
});
