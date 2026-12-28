import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  createEditor,
  type SerializedEditorState,
} from 'lexical';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const flags = vi.hoisted(() => ({ on: false }));
vi.mock('@core/constant/featureFlags', async (original) => ({
  ...(await original<object>()),
  get ENABLE_NEW_DOCUMENT_BLOCKS() {
    return flags.on;
  },
}));

import {
  MARKDOWN_ROLLBACK_VERSION,
  MARKDOWN_VERSION_COUNTER,
} from '../../version';
import {
  $applyDocumentMetadataFromSerialized,
  $getDocumentMetadata,
  documentMetadataPlugin,
} from './documentMetadataPlugin';

function versionAfterEdit(stored?: number) {
  const onVersionError = vi.fn();
  const editor = createEditor({
    onError: (error) => {
      throw error;
    },
  });
  if (stored !== undefined) {
    editor.update(
      () =>
        $applyDocumentMetadataFromSerialized({
          root: { $: { documentMetadata: { version: stored } } },
        } as unknown as SerializedEditorState),
      { discrete: true }
    );
  }
  documentMetadataPlugin({ onVersionError })(editor);
  editor.update(
    () => {
      $getRoot().append(
        $createParagraphNode().append($createTextNode('typed'))
      );
    },
    { discrete: true }
  );
  return {
    version: editor.getEditorState().read(() => $getDocumentMetadata().version),
    onVersionError,
  };
}

describe('the version an edit stamps', () => {
  beforeEach(() => {
    flags.on = false;
  });

  it('stays editable for the previous release while new blocks are off', () => {
    expect(versionAfterEdit().version).toBe(MARKDOWN_ROLLBACK_VERSION);
    expect(versionAfterEdit(9).version).toBe(MARKDOWN_ROLLBACK_VERSION);
  });

  it('keeps a newer stamp and still opens the document', () => {
    const { version, onVersionError } = versionAfterEdit(
      MARKDOWN_VERSION_COUNTER
    );
    expect(version).toBe(MARKDOWN_VERSION_COUNTER);
    expect(onVersionError).not.toHaveBeenCalled();
  });

  it('is the current version once new blocks are on', () => {
    flags.on = true;
    expect(versionAfterEdit().version).toBe(MARKDOWN_VERSION_COUNTER);
  });
});
