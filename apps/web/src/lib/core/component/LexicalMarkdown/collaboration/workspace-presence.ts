import type { PeerActivity } from '@rox-one/collaboration/collab/awareness';
import type { LexicalEditor } from 'lexical';
import {
  type Accessor,
  createEffect,
  createMemo,
  createSignal,
  onCleanup,
  untrack,
} from 'solid-js';

export type DocumentPeer = {
  user: { userId?: string; color?: string };
  selection: unknown;
  activity?: PeerActivity;
};
type ReadPresence = Accessor<DocumentPeer[]>;

/** How long after the last local edit this peer still shows as editing. */
const EDITING_MS = 5_000;
/** Republish well inside the 5 s awareness timeout, so idle readers stay listed. */
const HEARTBEAT_MS = 2_000;

// The pane can open before the live provider mounts or outlive a reconnect.
// Keep one reactive handle per editor, using its existing presence session.
function presence() {
  return {
    peers: createSignal<ReadPresence>(),
    commenting: createSignal(false),
  };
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
  const [active, setActive] = session(editor).peers;
  setActive(() => read);
  onCleanup(() => {
    if (active() === read) setActive(undefined);
  });
}

export function documentParticipants(editor: LexicalEditor) {
  return session(editor).peers[0]()?.() ?? [];
}

/** Marks whether the local user has a comment open in this editor's document. */
export function setDocumentCommenting(editor: LexicalEditor, open: boolean) {
  session(editor).commenting[1](open);
}

/**
 * Publishes what the local user is doing in the document: editing for a short
 * while after a local edit, otherwise commenting while a comment is open,
 * otherwise reading. Republishes while the page is visible so others keep
 * seeing an idle reader. Call `edited` after each local edit.
 */
export function publishDocumentActivity(
  editor: LexicalEditor,
  publish: (activity: PeerActivity) => void
) {
  const [editing, setEditing] = createSignal(false);
  const commenting = session(editor).commenting[0];
  const activity = createMemo<PeerActivity>(() => {
    if (editing()) return 'editing';
    return commenting() ? 'commenting' : 'reading';
  });
  createEffect(() => publish(activity()));

  const beat = () => {
    if (document.visibilityState !== 'hidden') publish(untrack(activity));
  };
  const heartbeat = setInterval(beat, HEARTBEAT_MS);
  document.addEventListener('visibilitychange', beat);
  let idle: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => {
    clearInterval(heartbeat);
    clearTimeout(idle);
    document.removeEventListener('visibilitychange', beat);
  });

  return {
    edited() {
      setEditing(true);
      clearTimeout(idle);
      idle = setTimeout(() => setEditing(false), EDITING_MS);
    },
  };
}
