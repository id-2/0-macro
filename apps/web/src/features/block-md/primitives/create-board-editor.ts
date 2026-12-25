import {
  type Accessor,
  type Component,
  createMemo,
  createSignal,
  type JSX,
} from 'solid-js';
import { v7 as uuidv7 } from 'uuid';
import type { BlockViewRow, CardPosition } from '../component/block-views';
import {
  type ArrowEnd,
  type BoardBox,
  type BoardChange,
  type BoardElement,
  endKey,
  groupOffset,
  MAX_BOARD_ELEMENTS,
  moveElement,
  pinCards,
  removeElement,
  resizeElement,
  type SectionContents,
  sectionContents,
} from '../component/board-elements';

export type BoardImage = Extract<BoardElement, { kind: 'image' }>;
type NestedBoardElement = Extract<BoardElement, { kind: 'board' }>;
export type PickedFile = { id: string; name: string; fileType: string };

/** Where a board's images and nested boards come from. */
export type BoardFiles = {
  /** Resolves to the uploaded file's id, or undefined when it fails. */
  upload: (file: File) => Promise<string | undefined>;
  /** Resolves to '' when the reader cannot load the image. */
  imageUrl: (source: BoardImage['source'], file: string) => Promise<string>;
  /** The document's current name, only for a reader who can open it. */
  DocumentName: Component<{ documentId: string }>;
  Picker: Component<{
    mode: 'image' | 'reference';
    onSelect: (file: PickedFile) => void;
    onClose: () => void;
    /** Size the rows and the search field for fingers. */
    touch?: boolean;
    children?: JSX.Element;
  }>;
};

export type BoardHost = {
  elements: Accessor<readonly BoardElement[]>;
  /** Saves a change; false when someone else changed the board first. */
  change: (change: BoardChange) => boolean;
  open: (element: NestedBoardElement) => void;
  files: BoardFiles;
};

const NO_CONTENTS: SectionContents = { rows: [], elements: [] };

export type Gesture = {
  mode: 'move' | 'resize';
  target: BoardBox;
  contents: SectionContents;
  offset: CardPosition;
};

type EditorOptions = {
  host: Accessor<BoardHost | undefined>;
  /** Every card, including those a filter hides: a section groups them all. */
  rows: Accessor<readonly BlockViewRow[]>;
  placed: Accessor<ReadonlyMap<string, CardPosition>>;
  editable: Accessor<boolean>;
  center: () => CardPosition;
};

/** The state of the elements one board shows: what is being dragged or
 * connected, and where everything is drawn meanwhile. */
export function createBoardEditor(options: EditorOptions) {
  const [gesture, setGesture] = createSignal<Gesture>();
  const [connecting, setConnecting] = createSignal<{ from?: ArrowEnd }>();
  const stored = createMemo(() => options.host()?.elements() ?? []);

  const shift = createMemo(() => {
    const current = gesture();
    if (current?.mode !== 'move') return;
    return {
      ...groupOffset(
        current.target,
        current.contents,
        options.placed(),
        current.offset
      ),
      current,
    };
  });
  const elements = createMemo((): readonly BoardElement[] => {
    const current = gesture();
    if (!current) return stored();
    const { target, contents, offset } = current;
    if (current.mode === 'resize')
      return stored().map((item) =>
        item.id === target.id ? resizeElement(target, offset.x, offset.y) : item
      );
    const by = shift();
    if (!by) return stored();
    const moving = new Set([target, ...contents.elements].map((e) => e.id));
    return stored().map((item) =>
      item.kind !== 'arrow' && moving.has(item.id)
        ? { ...item, x: item.x + by.x, y: item.y + by.y }
        : item
    );
  });
  /** Card positions, with a dragged section's cards moving along. */
  const positions = createMemo((): ReadonlyMap<string, CardPosition> => {
    const placed = options.placed();
    const by = shift();
    if (!by?.current.contents.rows.length) return placed;
    const next = new Map(placed);
    for (const { key } of by.current.contents.rows) {
      const point = placed.get(key);
      if (point) next.set(key, { x: point.x + by.x, y: point.y + by.y });
    }
    return next;
  });
  const extent = createMemo(() => {
    let width = 0;
    let height = 0;
    for (const item of elements()) {
      if (item.kind === 'arrow') continue;
      width = Math.max(width, item.x + item.width);
      height = Math.max(height, item.y + item.height);
    }
    return { width, height };
  });

  function save(change: BoardChange) {
    return options.host()?.change(change) ?? false;
  }
  function contentsOf(target: BoardBox) {
    return target.kind === 'section'
      ? sectionContents(target, options.rows(), options.placed(), stored())
      : NO_CONTENTS;
  }
  /** A section also saves where the cards it now holds are shown. */
  function saveSize(before: BoardBox | undefined, value: BoardBox) {
    return save({
      kind: 'board',
      elements: [{ before, value }],
      cards: pinCards(contentsOf(value).rows, options.placed()),
    });
  }
  function finish(current: Gesture) {
    const { mode, target, contents, offset } = current;
    if (!Math.round(offset.x) && !Math.round(offset.y)) return;
    if (mode === 'move')
      save(moveElement(target, contents, options.placed(), offset));
    else saveSize(target, resizeElement(target, offset.x, offset.y));
  }
  function add(
    element: BoardBox extends infer E
      ? E extends BoardBox
        ? Omit<E, 'id' | 'x' | 'y'>
        : never
      : never,
    middle = options.center()
  ) {
    return saveSize(undefined, {
      ...element,
      id: uuidv7(),
      x: Math.round(Math.max(0, middle.x - element.width / 2)),
      y: Math.round(Math.max(0, middle.y - element.height / 2)),
    });
  }

  return {
    stored,
    elements,
    positions,
    extent,
    connecting,
    editable: options.editable,
    /** Whether the board already holds as many elements as it can. */
    full: () => stored().length >= MAX_BOARD_ELEMENTS,
    /** The point new elements are centered on. */
    center: options.center,
    add,
    replace: (before: BoardElement, value: BoardElement) =>
      save({ kind: 'board', elements: [{ before, value }] }),
    remove: (element: BoardElement) => save(removeElement(stored(), element)),
    start: (mode: Gesture['mode'], target: BoardBox) =>
      setGesture({
        mode,
        target,
        contents: contentsOf(target),
        offset: { x: 0, y: 0 },
      }),
    drag: (offset: CardPosition) =>
      setGesture((current) => current && { ...current, offset }),
    cancel: () => setGesture(undefined),
    drop: () => {
      const current = gesture();
      setGesture(undefined);
      if (current) finish(current);
    },
    nudge: (mode: Gesture['mode'], target: BoardBox, offset: CardPosition) =>
      finish({ mode, target, contents: contentsOf(target), offset }),
    toggleConnecting: () =>
      setConnecting((current) => (current ? undefined : {})),
    /** Chooses the arrow's start, then its end. */
    connect: (point: ArrowEnd) => {
      const from = connecting()?.from;
      if (!from) {
        setConnecting({ from: point });
        return;
      }
      if (endKey(from) === endKey(point)) return;
      setConnecting(undefined);
      save({
        kind: 'board',
        elements: [
          {
            value: {
              kind: 'arrow',
              id: uuidv7(),
              from,
              to: point,
              label: '',
            },
          },
        ],
      });
    },
  };
}
export type BoardEditor = ReturnType<typeof createBoardEditor>;
