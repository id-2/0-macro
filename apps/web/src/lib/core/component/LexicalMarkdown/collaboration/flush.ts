import { createCommand, type LexicalEditor } from 'lexical';

/** Wait for queued editor writes and confirm that the WAL has been acknowledged. */
export const FLUSH_COLLABORATION_COMMAND = createCommand<
  (acked: boolean) => void
>('FLUSH_COLLABORATION_COMMAND');

export function flushCollaboration(editor: LexicalEditor): Promise<boolean> {
  return new Promise((resolve) => {
    if (!editor.dispatchCommand(FLUSH_COLLABORATION_COMMAND, resolve))
      resolve(false);
  });
}
