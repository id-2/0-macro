import type { WritableDocumentFile } from '@rox-one/extension-sdk';

/** The text the code block shows, downloads and autosaves, with no version check. */
type BlockText = {
  get: () => string | undefined;
  set: (text: string) => void;
};

/**
 * `file` for a document provider, keeping the block's own text at what the
 * provider last read or stored: an older copy would overwrite a provider's
 * save. An answer that arrives after someone typed in the built-in editor is
 * not applied to that text. `save` wraps the built-in editor's saves, so a
 * provider that replaces the editor reads the file after them.
 */
export function reportingText(file: WritableDocumentFile, text: BlockText) {
  let applied: string | undefined;
  let saving: Promise<void> | undefined;

  const report = (
    bytes: ArrayBuffer | Uint8Array,
    before: string | undefined
  ) => {
    const current = text.get();
    if (current !== before && current !== applied) return;
    applied = new TextDecoder().decode(bytes);
    text.set(applied);
  };

  /** `false` when the editor's last save failed: the block text is unsaved. */
  const editorSaved = async (): Promise<boolean> => {
    while (saving) {
      const last = saving;
      const saved = await last.then(
        () => true,
        () => false
      );
      // The editor saves again at once when text changed during a save.
      if (saving !== last) continue;
      saving = undefined;
      return saved;
    }
    return true;
  };

  const reporting: WritableDocumentFile = {
    async read() {
      const saved = await editorSaved();
      const before = text.get();
      const stored = await file.read();
      if (saved) report(stored.bytes, before);
      return stored;
    },
    async write(bytes, expectedVersion) {
      const before = text.get();
      const result = await file.write(bytes, expectedVersion);
      if ('saved' in result) report(bytes, before);
      return result;
    },
  };

  return {
    file: reporting,
    save(run: () => Promise<void>): Promise<void> {
      const current = run();
      saving = current;
      return current;
    },
  };
}
