// Web module of `rox.open-design`: the Open Design deck document provider.
// Edit core vendored from nexu-io/open-design (Apache-2.0); notice in
// extensions/rox.open-design/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
} from '@rox-one/extension-sdk';
import {
  DeckCard,
  TemplatePickerCard,
  toolChooseTemplate,
  toolCreateDeck,
} from './chat';
import { DeckEditor } from './deck-editor';
import manifest from './rox-extension.json';

export { TemplateGallery, type TemplatePick } from './template-gallery';
export {
  DECK_TEMPLATES,
  type DeckTemplate,
  loadTemplateDeck,
} from './templates';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    deckEditor: DeckEditor,
    toolChooseTemplate,
    toolCreateDeck,
    templatePickerCard: TemplatePickerCard,
    deckCard: DeckCard,
  },
});
