import { t } from '@app/lib/i18n';
import OpenIcon from '@icon/system/regular/arrow-right.svg';
import Move from '@icon/system/regular/arrows-out-cardinal.svg';
import NestedBoard from '@icon/system/regular/frame-corners.svg';
import Palette from '@icon/system/regular/palette.svg';
import Trash from '@icon/system/regular/trash.svg';
import { Key } from '@solid-primitives/keyed';
import { Button, Dropdown, TagDot } from '@ui';
import {
  createMemo,
  createResource,
  createSignal,
  For,
  type JSX,
  Match,
  onCleanup,
  Show,
  Switch,
} from 'solid-js';
import type {
  BoardEditor,
  BoardFiles,
  BoardHost,
  BoardImage,
  Gesture,
} from '../primitives/create-board-editor';
import type { BlockViewRow, CardPosition } from './block-views';
import {
  type ArrowEnd,
  arrowLine,
  BOARD_COLORS,
  type BoardArrow,
  type BoardBox,
  type BoardColor,
  type BoardElement,
  type BoardSection,
  cardRect,
  endKey,
  isBox,
  type Rect,
  stackBoxes,
} from './board-elements';

const FILLS: Record<BoardColor, string> = {
  gray: 'var(--color-ink-muted)',
  red: 'var(--color-red)',
  orange: 'var(--color-orange)',
  yellow: 'var(--color-yellow)',
  green: 'var(--color-green)',
  blue: 'var(--color-blue)',
  purple: 'var(--color-purple)',
};

/** A handle that moves or resizes an element by pointer or arrow keys. */
function GestureHandle(props: {
  editor: BoardEditor;
  mode: Gesture['mode'];
  element: BoardBox;
  zoom: number;
  label: string;
  class?: string;
  children: JSX.Element;
}) {
  let active: { pointer: number; x: number; y: number } | undefined;
  const offset = (event: PointerEvent, from: { x: number; y: number }) => ({
    x: (event.clientX - from.x) / props.zoom,
    y: (event.clientY - from.y) / props.zoom,
  });
  function cancel() {
    if (!active) return;
    active = undefined;
    props.editor.cancel();
  }
  // Pointer capture ends without an event when the handle is removed.
  onCleanup(cancel);
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      aria-label={props.label}
      tooltip={props.label}
      class={`touch-none ${props.class ?? ''}`}
      onPointerDown={(event) => {
        if (event.button !== 0 || !event.isPrimary) return;
        event.stopPropagation();
        event.currentTarget.setPointerCapture(event.pointerId);
        active = {
          pointer: event.pointerId,
          x: event.clientX,
          y: event.clientY,
        };
        props.editor.start(props.mode, props.element);
      }}
      onPointerMove={(event) => {
        if (active?.pointer === event.pointerId)
          props.editor.drag(offset(event, active));
      }}
      onPointerUp={(event) => {
        if (active?.pointer !== event.pointerId) return;
        props.editor.drag(offset(event, active));
        active = undefined;
        props.editor.drop();
      }}
      onPointerCancel={cancel}
      onLostPointerCapture={cancel}
      onKeyDown={(event) => {
        if (event.key === 'Escape' && active) {
          event.stopPropagation();
          cancel();
          return;
        }
        if (active || event.ctrlKey || event.metaKey || event.altKey) return;
        const step = event.shiftKey ? 64 : 8;
        const x =
          Number(event.key === 'ArrowRight') -
          Number(event.key === 'ArrowLeft');
        const y =
          Number(event.key === 'ArrowDown') - Number(event.key === 'ArrowUp');
        if (!x && !y) return;
        event.preventDefault();
        event.stopPropagation();
        props.editor.nudge(props.mode, props.element, {
          x: x * step,
          y: y * step,
        });
      }}
    >
      {props.children}
    </Button>
  );
}

function RemoveButton(props: { editor: BoardEditor; element: BoardElement }) {
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      aria-label={t('markdownEditor.boardRemove')}
      tooltip={t('markdownEditor.boardRemove')}
      onClick={() => props.editor.remove(props.element)}
    >
      <Trash class="size-4 touch:size-5" />
    </Button>
  );
}

function colorName(color: BoardColor) {
  return t(`markdownEditor.boardColor_${color}`);
}

function SectionColor(props: { editor: BoardEditor; section: BoardSection }) {
  return (
    <Dropdown>
      <Dropdown.Trigger
        variant="ghost"
        size="icon-sm"
        aria-label={t('markdownEditor.boardColor')}
        tooltip={t('markdownEditor.boardColor')}
      >
        <Palette class="size-4 touch:size-5" />
      </Dropdown.Trigger>
      <Dropdown.Content>
        <Dropdown.Group>
          <Dropdown.RadioGroup
            value={props.section.color}
            onChange={(value) => {
              const color = BOARD_COLORS.find((item) => item === value);
              if (color)
                props.editor.replace(props.section, {
                  ...props.section,
                  color,
                });
            }}
          >
            <For each={BOARD_COLORS}>
              {(color) => (
                <Dropdown.RadioItem value={color} closeOnSelect>
                  <TagDot fill={FILLS[color]} />
                  <span class="grow">{colorName(color)}</span>
                </Dropdown.RadioItem>
              )}
            </For>
          </Dropdown.RadioGroup>
        </Dropdown.Group>
      </Dropdown.Content>
    </Dropdown>
  );
}

/** A caption edited in place: saved on Enter or on leaving, dropped on
 * Escape. */
function CaptionInput(props: {
  value: string;
  label: string;
  class?: string;
  autofocus?: boolean;
  onSave: (value: string) => void;
  onDone?: () => void;
}) {
  let input!: HTMLInputElement;
  // Apart from the saved value, so someone else's edit cannot replace what is
  // being typed.
  const [draft, setDraft] = createSignal<string>();
  return (
    <input
      ref={(element) => {
        input = element;
        if (props.autofocus) queueMicrotask(() => element.focus());
      }}
      dir="auto"
      class={`min-w-0 bg-transparent text-ink outline-none placeholder:text-ink-placeholder ${props.class ?? ''}`}
      aria-label={props.label}
      placeholder={props.label}
      maxLength={200}
      value={draft() ?? props.value}
      onInput={(event) => setDraft(event.currentTarget.value)}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.isComposing) return;
        if (event.key === 'Escape') setDraft(undefined);
        if (event.key === 'Escape' || event.key === 'Enter') {
          event.preventDefault();
          input.blur();
        }
      }}
      onBlur={() => {
        const next = draft()?.trim();
        if (next !== undefined && next !== props.value) props.onSave(next);
        setDraft(undefined);
        props.onDone?.();
      }}
    />
  );
}

function ImageContent(props: {
  image: BoardImage;
  near: boolean;
  files: BoardFiles;
}) {
  const request = createMemo(
    () => (props.near ? `${props.image.source}:${props.image.file}` : false),
    false
  );
  const [url] = createResource(request, () =>
    props.files.imageUrl(props.image.source, props.image.file)
  );
  // Reading a pending resource would suspend, and so remount, the board.
  const [broken, setBroken] = createSignal<string>();
  const loaded = () =>
    url.state === 'ready' && url() !== broken() ? url() : undefined;
  const failed = () =>
    url.state === 'errored' || (url.state === 'ready' && !loaded());
  return (
    <Switch>
      <Match when={loaded()}>
        {(src) => (
          <img
            src={src()}
            alt={props.image.alt}
            onError={() => setBroken(src())}
            draggable={false}
            class="size-full rounded-lg object-contain"
          />
        )}
      </Match>
      <Match when={failed()}>
        <div
          role="status"
          class="flex size-full items-center justify-center rounded-lg border border-edge-muted bg-surface p-2 text-center text-xs text-ink-muted"
        >
          {t('markdownEditor.boardImageUnavailable')}
        </div>
      </Match>
    </Switch>
  );
}

function BoxElement(props: {
  editor: BoardEditor;
  host: BoardHost;
  element: BoardBox;
  /** Its place in the stack, larger sections first. */
  layer: number;
  zoom: number;
  near: boolean;
}) {
  const only = <K extends BoardBox['kind']>(kind: K) => {
    const { element } = props;
    return element.kind === kind
      ? (element as Extract<BoardBox, { kind: K }>)
      : undefined;
  };
  const tint = () => {
    const section = only('section');
    return section && FILLS[section.color];
  };
  return (
    <div
      data-board-element={props.element.id}
      class="group absolute rounded-xl"
      classList={{
        'border-2': props.element.kind === 'section',
        'border border-edge-muted bg-surface shadow-sm':
          props.element.kind === 'board',
      }}
      style={{
        left: `${props.element.x}px`,
        top: `${props.element.y}px`,
        width: `${props.element.width}px`,
        height: `${props.element.height}px`,
        'z-index': props.layer,
        'border-color': tint(),
        background: tint() && `color-mix(in oklch, ${tint()} 10%, transparent)`,
      }}
    >
      <Switch>
        <Match when={only('image')}>
          {(image) => (
            <ImageContent
              image={image()}
              near={props.near}
              files={props.host.files}
            />
          )}
        </Match>
        <Match when={only('board')}>
          {(nested) => (
            <div class="flex size-full flex-col justify-between gap-2 overflow-hidden p-3 pt-10">
              <span class="line-clamp-3 text-sm font-medium wrap-anywhere">
                <props.host.files.DocumentName
                  documentId={nested().documentId}
                />
              </span>
              <Button
                size="sm"
                variant="secondary"
                class="self-start"
                onClick={() => props.host.open(nested())}
              >
                {t('markdownEditor.boardOpen')}
                <OpenIcon class="size-4" />
              </Button>
            </div>
          )}
        </Match>
      </Switch>
      <div
        class="absolute inset-x-1 top-1 flex items-center gap-1"
        classList={{
          // Controls cover an image only while someone is working with it.
          'rounded-md bg-surface opacity-0 focus-within:opacity-100 group-hover:opacity-100 touch:opacity-100':
            props.element.kind === 'image' && props.editor.editable(),
        }}
      >
        <Show when={props.editor.editable()}>
          <GestureHandle
            editor={props.editor}
            mode="move"
            element={props.element}
            zoom={props.zoom}
            label={t('markdownEditor.boardMove')}
            class="cursor-grab active:cursor-grabbing"
          >
            <Move class="size-4 touch:size-5" />
          </GestureHandle>
        </Show>
        <Show when={props.element.kind === 'board'}>
          <NestedBoard class="size-4 shrink-0 text-ink-muted" />
        </Show>
        <Show when={only('section')} fallback={<span class="grow" />}>
          {(section) => (
            <Show
              when={props.editor.editable()}
              fallback={
                <span
                  dir="auto"
                  class="min-w-0 grow truncate px-2 font-semibold"
                >
                  {section().title}
                </span>
              }
            >
              <CaptionInput
                class="grow font-semibold"
                label={t('markdownEditor.boardSectionTitle')}
                value={section().title}
                onSave={(title) =>
                  props.editor.replace(section(), { ...section(), title })
                }
              />
              <SectionColor editor={props.editor} section={section()} />
            </Show>
          )}
        </Show>
        <Show when={props.editor.editable()}>
          <RemoveButton editor={props.editor} element={props.element} />
        </Show>
      </div>
      <Show when={props.editor.editable()}>
        <GestureHandle
          editor={props.editor}
          mode="resize"
          element={props.element}
          zoom={props.zoom}
          label={t('markdownEditor.boardResize')}
          class="absolute right-0 bottom-0 cursor-nwse-resize"
        >
          <span
            aria-hidden="true"
            class="size-2.5 border-r-2 border-b-2 border-ink-muted"
          />
        </GestureHandle>
      </Show>
    </div>
  );
}

function ArrowCaption(props: {
  editor: BoardEditor;
  arrow: BoardArrow;
  point: CardPosition;
}) {
  const [editing, setEditing] = createSignal(false);
  return (
    <Show when={props.editor.editable() || props.arrow.label}>
      <div
        data-board-arrow={props.arrow.id}
        class="absolute z-10 flex max-w-60 -translate-x-1/2 -translate-y-1/2 items-center rounded-md border border-edge-muted bg-surface text-xs"
        style={{ left: `${props.point.x}px`, top: `${props.point.y}px` }}
      >
        <Show
          when={props.editor.editable()}
          fallback={
            <span dir="auto" class="px-2 py-1 wrap-anywhere">
              {props.arrow.label}
            </span>
          }
        >
          <Show
            when={editing()}
            fallback={
              <Button
                size="sm"
                variant="ghost"
                aria-label={
                  props.arrow.label
                    ? t('markdownEditor.boardEditCaption', {
                        caption: props.arrow.label,
                      })
                    : t('markdownEditor.boardAddCaption')
                }
                onClick={() => setEditing(true)}
              >
                <span dir="auto" class="truncate">
                  {props.arrow.label || '…'}
                </span>
              </Button>
            }
          >
            <CaptionInput
              autofocus
              class="w-36 px-2 py-1"
              label={t('markdownEditor.boardCaption')}
              value={props.arrow.label}
              onSave={(label) =>
                props.editor.replace(props.arrow, { ...props.arrow, label })
              }
              onDone={() => setEditing(false)}
            />
          </Show>
          <RemoveButton editor={props.editor} element={props.arrow} />
        </Show>
      </div>
    </Show>
  );
}

type Endpoint = { key: string; end: ArrowEnd; rect: Rect; name: string };

/** Everything on the board except its cards, drawn beneath them. */
export function BoardElements(props: {
  editor: BoardEditor;
  host: BoardHost;
  rows: readonly BlockViewRow[];
  drag?: { key: string; point: CardPosition };
  zoom: number;
  near: (rect: Rect) => boolean;
}) {
  const boxes = createMemo(() => props.editor.elements().filter(isBox));
  // Resizing changes the stack. Reordering the page's nodes for it would take
  // the pointer and the focus from the one being resized.
  const layers = createMemo(
    () => new Map(stackBoxes(boxes()).map((item, index) => [item.id, index]))
  );
  const rects = createMemo(() => {
    const all = new Map<string, Rect>();
    if (!props.editor.elements().some((item) => item.kind === 'arrow'))
      return all;
    for (const item of boxes())
      all.set(endKey({ type: 'element', id: item.id }), item);
    const positions = props.editor.positions();
    for (const row of props.rows) {
      const point =
        props.drag?.key === row.key ? props.drag.point : positions.get(row.key);
      if (row.id && point)
        all.set(endKey({ type: 'block', id: row.id }), cardRect(point));
    }
    return all;
  });
  // An arrow to a card that is filtered out or deleted stays saved, undrawn.
  const arrows = createMemo(() =>
    props.editor.elements().flatMap((arrow) => {
      if (arrow.kind !== 'arrow') return [];
      const from = rects().get(endKey(arrow.from));
      const to = rects().get(endKey(arrow.to));
      return from && to
        ? [{ id: arrow.id, arrow, line: arrowLine(from, to) }]
        : [];
    })
  );
  return (
    <>
      <div class="absolute top-0 left-0 isolate">
        <Key each={boxes()} by="id">
          {(element) => (
            <BoxElement
              editor={props.editor}
              host={props.host}
              element={element()}
              layer={layers().get(element().id) ?? 0}
              zoom={props.zoom}
              near={props.near(element())}
            />
          )}
        </Key>
      </div>
      <Show when={arrows().length}>
        <svg
          aria-hidden="true"
          width="1"
          height="1"
          class="pointer-events-none absolute top-0 left-0 overflow-visible text-ink-muted"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linejoin="round"
          stroke-linecap="round"
        >
          <path
            d={arrows()
              .map((item) => item.line.path)
              .join('')}
          />
        </svg>
      </Show>
      <Key each={arrows()} by="id">
        {(item) => (
          <ArrowCaption
            editor={props.editor}
            arrow={item().arrow}
            point={item().line.label}
          />
        )}
      </Key>
    </>
  );
}

function endpoint(end: ArrowEnd, rect: Rect, name: string): Endpoint {
  return { key: endKey(end), end, rect, name };
}

/** While an arrow is being drawn, every card and element is a target. */
export function BoardConnectTargets(props: {
  editor: BoardEditor;
  /** The mounted cards. */
  rows: readonly BlockViewRow[];
}) {
  const active = createMemo(
    () => !!props.editor.connecting() && props.editor.editable()
  );
  const targets = createMemo((): Endpoint[] => {
    if (!active()) return [];
    const positions = props.editor.positions();
    return [
      // In stacking order, so a section does not cover what is inside it.
      ...stackBoxes(props.editor.elements().filter(isBox)).map((item) =>
        endpoint(
          { type: 'element', id: item.id },
          item,
          (item.kind === 'section' && item.title) ||
            t(`markdownEditor.boardKind_${item.kind}`)
        )
      ),
      ...props.rows.flatMap((row): Endpoint[] => {
        const point = positions.get(row.key);
        return row.id && point
          ? [
              endpoint(
                { type: 'block', id: row.id },
                cardRect(point),
                row.text || t('markdownEditor.emptyBlock')
              ),
            ]
          : [];
      }),
    ];
  });
  const chosen = (key: string) => {
    const from = props.editor.connecting()?.from;
    return !!from && endKey(from) === key;
  };
  return (
    <Key each={targets()} by="key">
      {(target) => (
        <button
          type="button"
          data-board-target={target().key}
          class="absolute z-20 rounded-xl border-2 border-dashed border-accent hover:bg-accent/10 focus-visible:bg-accent/10"
          classList={{ 'bg-accent/20': chosen(target().key) }}
          aria-pressed={chosen(target().key)}
          aria-label={t('markdownEditor.boardConnectTarget', {
            name: target().name,
          })}
          style={{
            left: `${target().rect.x}px`,
            top: `${target().rect.y}px`,
            width: `${target().rect.width}px`,
            height: `${target().rect.height}px`,
          }}
          onClick={() => props.editor.connect(target().end)}
        />
      )}
    </Key>
  );
}
