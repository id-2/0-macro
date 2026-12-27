import { describeDocumentProviderContract } from '@app/lib/extension-host/tests/document-provider-contract';
import { screen } from '@solidjs/testing-library';
import { annotateSourcePaths } from './deck-source';

const DECK =
  '<!doctype html><html><head><title>Deck</title></head><body><section><h1>Old title</h1></section></body></html>';
const h1Id = /<h1 data-od-source-path="([^"]+)"/.exec(
  annotateSourcePaths(DECK)
)?.[1] as string;
let edits = 0;

describeDocumentProviderContract({
  packageId: 'rox.open-design',
  fixture: { fileType: 'oddeck', text: DECK },
  opened: async (name) => {
    await screen.findByTitle(name);
  },
  // A text commit from the deck frame, as the edit bridge sends it.
  edit: async (name) => {
    const frame = (await screen.findByTitle(name)) as HTMLIFrameElement;
    edits += 1;
    window.dispatchEvent(
      new MessageEvent('message', {
        data: { type: 'od-edit-text-commit', id: h1Id, value: `Edit ${edits}` },
        source: frame.contentWindow,
      })
    );
  },
  edited: '<h1>Edit ',
});
