import {
  EphemeralStore,
  type EphemeralStoreEvent,
  type PeerID,
  type Value,
} from 'loro-crdt';
import {
  type Accessor,
  createSignal,
  getOwner,
  onCleanup,
  untrack,
} from 'solid-js';
import { getRandomPaletteColor } from '../internal/palette';
import type { RawUpdate } from './shared';

/** The default timeout for a user's awareness is 10 seconds */
const DEFAULT_AWARENESS_TIMEOUT = 10_000;

/**
 * What a peer is doing in the document. A person reads, edits or comments; an
 * agent edits, or thinks while it holds the document between edits.
 */
export const PEER_ACTIVITIES = [
  'reading',
  'editing',
  'commenting',
  'thinking',
] as const;
export type PeerActivity = (typeof PEER_ACTIVITIES)[number];

/** Narrows an activity read off the wire; peers may send anything. */
export function isPeerActivity(value: unknown): value is PeerActivity {
  return PEER_ACTIVITIES.includes(value as PeerActivity);
}

type PeerAwarenessRaw<EncodedSelection extends Value = Value> = {
  user: { userId: string | undefined; color: string; peerId: PeerID };
  selection: EncodedSelection | undefined;
  /** Absent from peers that never publish one. */
  activity?: PeerActivity;
};

export type PeerAwareness<DecodedSelection> = {
  user: { userId: string | undefined; color: string; peerId: PeerID };
  selection: DecodedSelection | undefined;
  activity?: PeerActivity;
};

/**
 * A codec for encoding and decoding selections
 *
 * Selections require encoding / decoding, because they likely contain a [LoroCursor]
 * Which is a wasm ptr, which is not structured clonable.
 *
 * To transmit LoroCursor over the wire, we need to use the LoroCursor.encode() method
 *
 * The `encode` method on the codec, is responsible for encoding all cursors in the selection
 *
 * @typeParam DecodedSelection - The decoded selection type
 * @typeParam EncodedSelection - The encoded selection type, should be Structured Clonable
 */
export type SelectionCodec<DecodedSelection, EncodedSelection extends Value> = {
  /** Encodes a decoded selection into an encoded selection
   *
   * @param selection - The decoded selection
   * @returns The encoded selection
   * */
  encode: (selection: DecodedSelection) => EncodedSelection;
  /** Decodes an encoded selection into a decoded selection
   *
   * @param serialized - The encoded selection
   * @returns The decoded selection
   * */
  decode: (encoded: EncodedSelection) => DecodedSelection;
};

export type Awareness<DecodedSelection> = {
  /** Signal containing the decoded local awareness */
  readonly local: Accessor<PeerAwareness<DecodedSelection>>;
  /** Signal containing the all decoded remote awarenesses */
  readonly remote: Accessor<PeerAwareness<DecodedSelection>[]>;
  updateRemoteAwareness: (
    peerId: PeerID,
    selection: DecodedSelection | undefined
  ) => void;
  updateLocalAwareness: (selection: DecodedSelection | undefined) => void;
  /** Imports remote awareness updates
   *
   * @param update - The update to import
   * */
  importRemoteAwareness: (update: RawUpdate) => void;
  /** Returns the encoded local awareness as a [RawUpdate] */
  getEncodedLocalAwareness: () => RawUpdate;
};

/** An awareness that also publishes what the local peer is doing. */
export type ActivityAwareness<DecodedSelection> =
  Awareness<DecodedSelection> & {
    /**
     * Publishes the local peer's activity. Republishing the same value keeps
     * the peer present for others past the awareness timeout.
     */
    updateLocalActivity: (activity: PeerActivity) => void;
    /** Drops the local selection while keeping the peer present. */
    clearLocalSelection: () => void;
  };

/** Creates a new awareness object
 * that keeps track of each peer's "awareness" within the document
 * The awareness is defined by a selection, which stores arbitrary information
 * about the user's cursor position, selection, etc.
 *
 * @param peerId - The peer ID of the awareness
 * @param userId - The user ID of the awareness
 * @param selectionCodec - The codec to use for encoding and decoding selections
 * @param options - Optional options for the awareness
 * @returns The new awareness object
 */
export function createAwareness<
  EncodedSelection extends Value,
  DecodedSelection,
>(
  peerId: PeerID,
  userId: string | undefined,
  selectionCodec: SelectionCodec<DecodedSelection, EncodedSelection>,
  options?: {
    timeout?: number;
  }
): ActivityAwareness<DecodedSelection> {
  // Initialize the ephemeral store
  // By default, each peer awareness will timeout after 5 seconds of inactivity
  const store = new EphemeralStore<
    Record<string, PeerAwarenessRaw<EncodedSelection> | undefined>
  >(options?.timeout ?? DEFAULT_AWARENESS_TIMEOUT);
  let disposed = false;
  let activity: PeerActivity | undefined;
  if (getOwner())
    onCleanup(() =>
      queueMicrotask(() => {
        disposed = true;
        store.destroy();
        store.inner.free();
      })
    );

  // Initialize user awareness with a random color
  const color = getRandomPaletteColor();

  // Initialize the local peer's awareness
  const initialLocalPeerAwarenessRaw: PeerAwarenessRaw<EncodedSelection> = {
    user: {
      userId,
      color,
      peerId,
    },
    selection: undefined,
  };

  store.set(peerId, initialLocalPeerAwarenessRaw);

  // The local signal contains the deserialized version
  const [local, setLocal] = createSignal<PeerAwareness<DecodedSelection>>({
    user: initialLocalPeerAwarenessRaw.user,
    selection: undefined,
  });

  const [remote, setRemote] = createSignal<PeerAwareness<DecodedSelection>[]>(
    []
  );

  // Peers republish unchanged state to stay present; skip decoding and
  // notifying readers when nothing they would see has changed.
  let shownRemote: [string, PeerAwarenessRaw<EncodedSelection>][] = [];
  const updateRemoteAwarenessSignal = () => {
    const next = Object.entries(store.getAllStates()).filter(
      (entry): entry is [string, PeerAwarenessRaw<EncodedSelection>] => {
        const [id, awareness] = entry;
        return (
          peerId !== id && !!awareness && awareness?.selection !== undefined
        );
      }
    );
    if (
      next.length === shownRemote.length &&
      next.every(
        ([id, awareness], i) =>
          shownRemote[i][0] === id && sameValue(shownRemote[i][1], awareness)
      )
    )
      return;
    shownRemote = next;

    setRemote(
      next.map(
        ([, awareness]) =>
          decodeAwareness(
            awareness,
            selectionCodec
          ) as PeerAwareness<DecodedSelection>
      )
    );
  };

  /** Update the local awareness signal with the vaue from the store */
  const updateLocalAwarenessSignal = () => {
    const awareness = store.get(peerId);
    const decodedAwareness = decodeAwareness(awareness, selectionCodec);
    if (decodedAwareness) {
      setLocal(decodedAwareness);
    }
  };

  const updateAwarenessSignals = (update: EphemeralStoreEvent) => {
    const changes = [...update.added, ...update.removed, ...update.updated];
    if (changes.length === 0) return;

    if (update.by === 'local' && changes.includes(peerId)) {
      updateLocalAwarenessSignal();
      return;
    } else {
      updateRemoteAwarenessSignal();
      return;
    }
  };

  const updatePeerAwareness = (
    id: PeerID,
    selection: DecodedSelection | undefined
  ) => {
    if (disposed) return;
    if (selection === undefined) {
      store.set(id, undefined);
      return;
    }

    const currAwareness = untrack(local);
    const newAwareness = encodeAwareness(
      {
        user: currAwareness.user,
        selection: selection,
        activity: id === peerId ? activity : undefined,
      },
      selectionCodec
    );
    store.set(id, newAwareness);
  };

  const clearLocalSelection = () => {
    if (disposed) return;
    const current = store.get(peerId);
    if (current?.selection == null) return;
    store.set(peerId, { ...current, selection: undefined });
  };

  const updateLocalActivity = (next: PeerActivity) => {
    if (disposed) return;
    activity = next;
    // Keep the encoded selection as it is: only the activity changes.
    const current = store.get(peerId) ?? {
      user: untrack(local).user,
      selection: undefined,
    };
    store.set(peerId, { ...current, activity: next });
  };

  const updateLocalAwareness = (selection: DecodedSelection | undefined) => {
    updatePeerAwareness(peerId, selection);
  };

  const updateRemoteAwareness = (
    id: PeerID,
    selection: DecodedSelection | undefined
  ) => {
    if (id === peerId) {
      return;
    }
    updatePeerAwareness(id, selection);
  };

  const importRemoteAwareness = (update: RawUpdate) => {
    if (disposed) return;
    store.apply(update);
  };

  const getEncodedLocalAwareness = () => {
    if (disposed) return new Uint8Array();
    return store.encode(peerId);
  };

  // Listen for changes to the ephemeral store
  store.subscribe((update) => {
    // HACK: loro-crdt has a bug with [`EphemeralStore.subscribe`] which breaks
    // recursive aliasing. This is a workaround for now.
    queueMicrotask(() => {
      if (disposed) return;
      updateAwarenessSignals(update);
    });
  });

  return {
    local,
    remote,
    updateLocalAwareness,
    updateRemoteAwareness,
    importRemoteAwareness,
    getEncodedLocalAwareness,
    updateLocalActivity,
    clearLocalSelection,
  };
}

/** Structural equality for awareness values: plain objects, arrays, bytes and scalars. */
function sameValue(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (a instanceof Uint8Array || b instanceof Uint8Array)
    return (
      a instanceof Uint8Array &&
      b instanceof Uint8Array &&
      a.length === b.length &&
      a.every((byte, i) => byte === b[i])
    );
  if (!a || !b || typeof a !== 'object' || typeof b !== 'object') return false;
  const keys = Object.keys(a);
  return (
    keys.length === Object.keys(b).length &&
    keys.every((key) =>
      sameValue(
        (a as Record<string, unknown>)[key],
        (b as Record<string, unknown>)[key]
      )
    )
  );
}

/** Decodes an awareness object from a raw update */
function decodeAwareness<EncodedSelection extends Value, DecodedSelection>(
  awareness: PeerAwarenessRaw<EncodedSelection> | undefined,
  codec: SelectionCodec<DecodedSelection, EncodedSelection>
): PeerAwareness<DecodedSelection> | undefined {
  if (!awareness) {
    return undefined;
  }

  const activity = isPeerActivity(awareness.activity)
    ? awareness.activity
    : undefined;
  if (!awareness.selection) {
    return {
      user: awareness.user,
      selection: undefined,
      activity,
    };
  }
  const encodedSelection = awareness.selection;

  return {
    user: awareness.user,
    selection: codec.decode(encodedSelection),
    activity,
  };
}

/** Encodes an awareness object into a decoded awareness to be stored in the store
 *
 * @param awareness - The awareness object to encode
 * @param codec - The codec to use for encoding
 * @returns The encoded awareness
 */
function encodeAwareness<DecodedSelection extends Value>(
  awareness: PeerAwareness<unknown>,
  codec: SelectionCodec<any, DecodedSelection>
) {
  if (!awareness.selection) {
    return {
      user: awareness.user,
      selection: undefined,
      activity: awareness.activity,
    };
  }

  const encodedSelection = codec.encode(awareness.selection);

  return {
    user: awareness.user,
    selection: encodedSelection,
    activity: awareness.activity,
  };
}

/** Checks if an awareness object has a selection */
export function isAwarenessWithSelection<DecodedSelection>(
  awareness: PeerAwareness<DecodedSelection | undefined>
): awareness is PeerAwareness<DecodedSelection> {
  return awareness?.selection !== undefined;
}
