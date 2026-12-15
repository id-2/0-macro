import type { LexicalEditor } from 'lexical';
import { type Accessor, createSignal, onCleanup } from 'solid-js';

type Participant = { user: { userId?: string }; selection: unknown };
type ReadPresence = Accessor<Participant[]>;

// The pane can open before the live provider mounts or outlive a reconnect.
// Keep one reactive handle per editor, using its existing presence session.
function presence() {
  return createSignal<ReadPresence>();
}
const sessions = new WeakMap<LexicalEditor, ReturnType<typeof presence>>();

function session(editor: LexicalEditor) {
  const existing = sessions.get(editor);
  if (existing) return existing;
  const entry = presence();
  sessions.set(editor, entry);
  return entry;
}

export function attachDocumentPresence(
  editor: LexicalEditor,
  read: ReadPresence
) {
  const [active, setActive] = session(editor);
  setActive(() => read);
  onCleanup(() => {
    if (active() === read) setActive(undefined);
  });
}

export function documentParticipants(editor: LexicalEditor) {
  return session(editor)[0]()?.() ?? [];
}
