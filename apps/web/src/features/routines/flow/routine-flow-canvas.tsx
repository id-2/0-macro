import ArrowDown from '@icon/system/regular/arrow-down.svg';
import Undo from '@icon/system/regular/arrow-u-up-left.svg';
import Redo from '@icon/system/regular/arrow-u-up-right.svg';
import ArrowUp from '@icon/system/regular/arrow-up.svg';
import Fit from '@icon/system/regular/arrows-out.svg';
import Code from '@icon/system/regular/code.svg';
import Minus from '@icon/system/regular/minus.svg';
import Plus from '@icon/system/regular/plus.svg';
import Sparkle from '@icon/system/regular/sparkle.svg';
import {
  type Camera,
  INITIAL_CAMERA,
  type Point,
  screenToWorld,
  zoomAt,
} from '@rox-one/graphics';
import { Button } from '@ui';
import {
  createEffect,
  createMemo,
  createSignal,
  createUniqueId,
  For,
  on,
  onCleanup,
  onMount,
  Show,
} from 'solid-js';
import {
  type Change,
  connectOrder,
  fitCards,
  HEIGHT,
  linkPath,
  type Port,
  portPoint,
  resolveLayout,
  reveal,
  sameLayout,
  sameOrder,
  stepOrder,
  WIDTH,
} from './flow-board';
import type { FlowCanvasProps, FlowLayout } from './types';
import './routine-flow.css';

type Gesture = {
  pointer: number;
  start: Point;
  camera: Camera;
  order: readonly string[];
  layout: FlowLayout;
  moved: boolean;
} & (
  | { kind: 'pan' }
  | { kind: 'move'; id: string; origin: Point }
  | { kind: 'connect'; port: Port }
);

type History = { undo: Change[]; redo: Change[] };

function portAt(target: EventTarget | null): Port | undefined {
  if (!(target instanceof Element)) return;
  const port = target.closest<HTMLElement>('[data-flow-port]');
  const side = port?.dataset.flowPort;
  const id = port?.dataset.nodeId;
  if (id && (side === 'input' || side === 'output')) return { id, side };
}

export function RoutineFlowCanvas(props: FlowCanvasProps) {
  return (
    <Show when={props.boardKey} keyed>
      {(_key) => <Board {...props} />}
    </Show>
  );
}

function Board(props: FlowCanvasProps) {
  let viewport!: HTMLDivElement;
  let disposed = false;
  let gesture: Gesture | undefined;
  const helpId = createUniqueId();
  const cards = new Map<string, HTMLButtonElement>();
  const labels = () => props.labels;
  const order = createMemo(() => props.nodes.map((node) => node.id), [], {
    equals: sameOrder,
  });
  const byId = createMemo(
    () => new Map(props.nodes.map((node) => [node.id, node]))
  );
  const selected = () => props.selectedId ?? order()[0];
  const index = () => order().indexOf(selected() ?? '');
  const valid = () =>
    order().length === new Set(order()).size &&
    order().every((id) => id.trim());
  const [camera, setCamera] = createSignal<Camera>(INITIAL_CAMERA);
  const [vertical, setVertical] = createSignal(false);
  const [moving, setMoving] = createSignal<{ id: string; point: Point }>();
  const [pending, setPending] = createSignal<Port>();
  const [wire, setWire] = createSignal<{ port: Port; point: Point }>();
  const [invalid, setInvalid] = createSignal(false);
  const [writing, setWriting] = createSignal(false);
  const [history, setHistory] = createSignal<History>({ undo: [], redo: [] });
  const locked = () =>
    !!(props.readOnly || props.busy || writing() || !valid());
  const orderLocked = () => !!props.orderLocked || locked();
  const placed = createMemo(() =>
    resolveLayout(order(), props.layout, vertical())
  );
  const positions = createMemo(() => {
    const move = moving();
    if (!move || locked()) return placed();
    return new Map(placed()).set(move.id, move.point);
  });
  const size = () => ({
    width: viewport.clientWidth,
    height: viewport.clientHeight,
  });
  const center = () => ({
    x: viewport.clientWidth / 2,
    y: viewport.clientHeight / 2,
  });
  function zoom(factor: number, anchor = center()) {
    setCamera((c) =>
      zoomAt(c, anchor, Math.min(2, Math.max(0.01, c.scale * factor)))
    );
  }
  function fitView(initial = false) {
    const view = size();
    if (!view.width || !view.height) return;
    const next = fitCards(positions(), view);
    const focus = positions().get(selected() ?? '');
    setCamera(
      initial && focus && next.scale < 0.75 ? reveal(next, focus, view) : next
    );
  }
  function showCard(id: string) {
    const point = placed().get(id);
    if (point && viewport.clientWidth && viewport.clientHeight)
      setCamera((c) => reveal(c, point, size()));
  }
  function clearGesture() {
    gesture = undefined;
    setMoving(undefined);
    setWire(undefined);
  }
  function cancel() {
    clearGesture();
    setPending(undefined);
    setInvalid(false);
  }
  onCleanup(() => {
    disposed = true;
  });
  createEffect(
    on(
      () => props.selectedId,
      (id) => {
        if (id && !gesture) showCard(id);
      },
      { defer: true }
    )
  );
  createEffect(
    on(
      [() => props.readOnly, () => props.orderLocked],
      () => {
        cancel();
        setHistory({ undo: [], redo: [] });
      },
      { defer: true }
    )
  );
  onMount(() => {
    let initialized = false;
    const resize = () => {
      if (!viewport.clientWidth || !viewport.clientHeight) return;
      if (!initialized) {
        setVertical(viewport.clientWidth < 530);
        initialized = true;
      }
      fitView(true);
    };
    resize();
    const observer = new ResizeObserver(resize);
    observer.observe(viewport);
    const wheel = (event: WheelEvent) => {
      if (
        gesture ||
        (!event.ctrlKey && !event.metaKey && !event.shiftKey && !event.deltaX)
      )
        return;
      event.preventDefault();
      if (event.ctrlKey || event.metaKey)
        zoom(Math.exp(-event.deltaY * 0.003), local(event));
      else
        setCamera((c) => ({
          ...c,
          x: c.x - (event.deltaX || event.deltaY),
          y: c.y - (event.shiftKey ? 0 : event.deltaY),
        }));
    };
    viewport.addEventListener('wheel', wheel, { passive: false });
    onCleanup(() => {
      observer.disconnect();
      viewport.removeEventListener('wheel', wheel);
    });
  });

  // Vetoes and stale undo frames must not replace the host's newer order.
  function current(edit: Change, side: 'before' | 'after') {
    return edit.kind === 'order'
      ? sameOrder(order(), edit[side])
      : sameLayout(props.layout, edit[side]);
  }
  function available(direction: 'undo' | 'redo') {
    const edit = history()[direction].at(-1);
    return (
      !!edit &&
      !(edit.kind === 'order' ? orderLocked() : locked()) &&
      current(edit, direction === 'undo' ? 'after' : 'before')
    );
  }
  async function apply(
    edit: Change,
    direction: 'new' | 'undo' | 'redo' = 'new'
  ) {
    if (edit.kind === 'order' ? orderLocked() : locked()) return;
    const before = direction === 'undo' ? 'after' : 'before';
    const after = direction === 'undo' ? 'before' : 'after';
    if (!current(edit, before) || current(edit, after)) return;
    const snapshot = history();
    const active = viewport.ownerDocument.activeElement;
    cancel();
    setWriting(true);
    try {
      if (edit.kind === 'order') {
        const ok = await props.onReorder(edit[after]);
        if (!ok) {
          if (!disposed) setInvalid(true);
          return;
        }
      } else props.onLayout(edit[after]);
      if (disposed || snapshot !== history()) return;
      if (!current(edit, after)) {
        setInvalid(true);
        return;
      }
      if (direction === 'undo') {
        setHistory({
          undo: snapshot.undo.slice(0, -1),
          redo: [...snapshot.redo, edit],
        });
      } else {
        setHistory({
          undo: [...snapshot.undo.slice(-49), edit],
          redo: direction === 'redo' ? snapshot.redo.slice(0, -1) : [],
        });
      }
    } catch {
      if (!disposed) setInvalid(true);
    } finally {
      if (!disposed) {
        setWriting(false);
        // Moving a keyed DOM node or temporarily locking ports can blur focus.
        if (
          active instanceof HTMLElement &&
          viewport.contains(active) &&
          viewport.ownerDocument.activeElement === viewport.ownerDocument.body
        )
          active.focus({ preventScroll: true });
      }
    }
  }
  async function replay(direction: 'undo' | 'redo') {
    const edit = history()[direction].at(-1);
    if (edit && available(direction)) await apply(edit, direction);
  }
  async function reorder(next: readonly string[] | undefined) {
    if (next) await apply({ kind: 'order', before: order(), after: next });
  }
  async function shift(id: string, by: -1 | 1) {
    await reorder(stepOrder(order(), id, by));
    if (!disposed) showCard(id);
  }
  async function move(id: string, point: Point) {
    if (!placed().has(id) || locked()) return;
    const after = new Map(placed()).set(id, point);
    await apply({
      kind: 'move',
      before: { ...props.layout },
      after: Object.fromEntries(after),
    });
  }
  async function connect(port: Port, source = pending()) {
    if (orderLocked()) return;
    setInvalid(false);
    if (!source) {
      setPending(port);
      return;
    }
    setPending(undefined);
    if (source.id === port.id && source.side === port.side) return;
    const next = connectOrder(order(), source, port);
    if (!next) {
      setInvalid(true);
      return;
    }
    await reorder(next);
  }

  function local(e: MouseEvent) {
    const rect = viewport.getBoundingClientRect();
    return { x: e.clientX - rect.left, y: e.clientY - rect.top };
  }
  function start(e: PointerEvent) {
    if (
      e.button !== 0 ||
      gesture ||
      !e.isPrimary ||
      !(e.target instanceof Element)
    )
      return;
    const card = e.target.closest<HTMLButtonElement>('[data-flow-card]');
    const port = portAt(e.target);
    const id = card?.dataset.flowCard;
    const origin = id && placed().get(id);
    const base = {
      pointer: e.pointerId,
      start: local(e),
      camera: camera(),
      order: order(),
      layout: props.layout,
      moved: false,
    };
    if (port && !orderLocked()) gesture = { ...base, kind: 'connect', port };
    else if (id && origin && !locked())
      gesture = { ...base, kind: 'move', id, origin };
    else gesture = { ...base, kind: 'pan' };
    const target = e.target.closest('button') ?? viewport;
    target.setPointerCapture(e.pointerId);
  }
  function update(e: PointerEvent) {
    const g = gesture;
    if (!g || g.pointer !== e.pointerId) return;
    const p = local(e);
    const dx = p.x - g.start.x,
      dy = p.y - g.start.y;
    if (!g.moved && Math.hypot(dx, dy) < 5) return;
    g.moved = true;
    if (g.kind === 'pan')
      setCamera({ ...g.camera, x: g.camera.x + dx, y: g.camera.y + dy });
    else if (g.kind === 'move')
      setMoving({
        id: g.id,
        point: {
          x: Math.round(g.origin.x + dx / g.camera.scale),
          y: Math.round(g.origin.y + dy / g.camera.scale),
        },
      });
    else setWire({ port: g.port, point: screenToWorld(g.camera, p) });
  }
  async function finish(e: PointerEvent) {
    const g = gesture;
    if (!g || g.pointer !== e.pointerId) return;
    update(e);
    const drag = moving();
    clearGesture();
    if (!sameOrder(order(), g.order) || !sameLayout(props.layout, g.layout))
      return;
    if (g.kind === 'connect') {
      if (!g.moved) return connect(g.port);
      const target = viewport.ownerDocument.elementFromPoint(
        e.clientX,
        e.clientY
      );
      const port = target && viewport.contains(target) && portAt(target);
      setPending(undefined);
      if (port) await connect(port, g.port);
      return;
    }
    if (drag && g.kind === 'move') await move(g.id, drag.point);
    else if (!g.moved && e.target instanceof Element) {
      const id =
        e.target.closest<HTMLElement>('[data-flow-card]')?.dataset.flowCard;
      if (id) props.onSelect(id);
      else cancel();
    }
  }

  async function keys(e: KeyboardEvent) {
    if (e.isComposing || e.defaultPrevented) return;
    const key = e.key.toLowerCase();
    if (e.metaKey || e.ctrlKey) {
      if (locked() || (key !== 'z' && key !== 'y')) return;
      e.preventDefault();
      e.stopPropagation();
      await replay(key === 'y' || e.shiftKey ? 'redo' : 'undo');
      return;
    }
    if (key === 'escape') {
      cancel();
      return;
    }
    if (key === '+' || key === '=' || key === '-' || key === '0') {
      e.preventDefault();
      if (key === '0') fitView();
      else zoom(key === '-' ? 0.8 : 1.25);
      return;
    }
    if (!key.startsWith('arrow') || !(e.target instanceof Element)) return;
    const id =
      e.target.closest<HTMLElement>('[data-flow-node]')?.dataset.flowNode;
    if (!id) return;
    e.preventDefault();
    e.stopPropagation();
    const by = key === 'arrowright' || key === 'arrowdown' ? 1 : -1;
    if (e.altKey) {
      if (!orderLocked()) await shift(id, by);
      return;
    }
    if (e.shiftKey) {
      const p = placed().get(id);
      if (!p || locked()) return;
      const horizontal = key === 'arrowleft' || key === 'arrowright';
      await move(id, {
        x: p.x + (horizontal ? 12 * by : 0),
        y: p.y + (horizontal ? 0 : 12 * by),
      });
      if (!disposed) showCard(id);
      return;
    }
    const next = order()[order().indexOf(id) + by];
    if (!next) return;
    props.onSelect(next);
    cards.get(next)?.focus({ preventScroll: true });
    showCard(next);
  }

  const links = createMemo(() => {
    const ids = order(),
      points = positions(),
      down = vertical();
    return ids.slice(1).flatMap((id, i) => {
      const prev = ids[i];
      if (!prev) return [];
      const start = points.get(prev);
      const end = points.get(id);
      if (!start || !end) return [];
      const from = portPoint(start, 'output', down);
      const to = portPoint(end, 'input', down);
      const detour = down
        ? to.y < from.y || to.y - from.y > HEIGHT + 64
        : to.x < from.x || to.x - from.x > WIDTH + 76;
      return { from: prev, to: id, ...linkPath(from, to, down, detour) };
    });
  });
  const preview = createMemo(() => {
    const w = wire();
    if (!w || orderLocked()) return;
    const p = positions().get(w.port.id);
    if (!p) return;
    const anchor = portPoint(p, w.port.side, vertical());
    return w.port.side === 'input'
      ? linkPath(w.point, anchor, vertical(), false)
      : linkPath(anchor, w.point, vertical(), false);
  });
  const place = (id: string) => {
    const p = positions().get(id);
    return p ? `translate(${p.x}px,${p.y}px)` : undefined;
  };
  const paneStyle = () => {
    const c = camera();
    return {
      'background-size': `${Math.max(8, c.scale * 18)}px ${Math.max(8, c.scale * 18)}px`,
      'background-position': `${c.x}px ${c.y}px`,
    };
  };

  return (
    <section
      class="routine-flow"
      aria-label={labels().board}
      aria-busy={writing() || props.busy}
      onKeyDown={keys}
    >
      <div class="routine-flow-tools">
        <Button
          type="button"
          size="icon-sm"
          variant="ghost"
          aria-label={labels().zoomOut}
          tooltip={labels().zoomOut}
          onClick={() => zoom(0.8)}
        >
          <Minus class="size-4" />
        </Button>
        <span class="routine-flow-scale">
          {Math.round(camera().scale * 100)}%
        </span>
        <Button
          type="button"
          size="icon-sm"
          variant="ghost"
          aria-label={labels().zoomIn}
          tooltip={labels().zoomIn}
          onClick={() => zoom(1.25)}
        >
          <Plus class="size-4" />
        </Button>
        <Button
          type="button"
          size="icon-sm"
          variant="ghost"
          aria-label={labels().fit}
          tooltip={labels().fit}
          onClick={() => fitView()}
        >
          <Fit class="size-4" />
        </Button>
        <Show
          when={!props.readOnly}
          fallback={<span>{labels().readOnly}</span>}
        >
          <span class="routine-flow-rule" />
          <Button
            type="button"
            size="icon-sm"
            variant="ghost"
            disabled={!available('undo')}
            aria-label={labels().undo}
            tooltip={labels().undo}
            onClick={() => replay('undo')}
          >
            <Undo class="size-4" />
          </Button>
          <Button
            type="button"
            size="icon-sm"
            variant="ghost"
            disabled={!available('redo')}
            aria-label={labels().redo}
            tooltip={labels().redo}
            onClick={() => replay('redo')}
          >
            <Redo class="size-4" />
          </Button>
          <span class="routine-flow-rule" />
          <Button
            type="button"
            size="icon-sm"
            variant="ghost"
            disabled={orderLocked() || index() <= 0}
            aria-label={labels().earlier}
            tooltip={labels().earlier}
            onClick={() => {
              const node = selected();
              if (node) return shift(node, -1);
            }}
          >
            <ArrowUp class="size-4" />
          </Button>
          <Button
            type="button"
            size="icon-sm"
            variant="ghost"
            disabled={
              orderLocked() || index() < 0 || index() === order().length - 1
            }
            aria-label={labels().later}
            tooltip={labels().later}
            onClick={() => {
              const node = selected();
              if (node) return shift(node, 1);
            }}
          >
            <ArrowDown class="size-4" />
          </Button>
        </Show>
      </div>
      <div
        ref={viewport}
        class="routine-flow-viewport"
        data-testid="routine-flow-viewport"
        onPointerDown={start}
        onPointerMove={update}
        onPointerUp={finish}
        onPointerCancel={clearGesture}
        onLostPointerCapture={clearGesture}
        style={paneStyle()}
      >
        <Show
          when={order().length && valid()}
          fallback={
            <span>{order().length ? labels().invalid : labels().empty}</span>
          }
        >
          <div
            class="routine-flow-plane"
            style={{
              transform: `translate(${camera().x}px,${camera().y}px) scale(${camera().scale})`,
            }}
          >
            <svg
              width="1"
              height="1"
              overflow="visible"
              aria-hidden="true"
              class="routine-flow-links"
            >
              <For each={links()}>
                {(link) => (
                  <g
                    data-selected={
                      link.from === selected() || link.to === selected()
                    }
                  >
                    <path
                      d={link.path}
                      fill="none"
                      stroke="currentColor"
                      stroke-width="2"
                    />
                    <path d={link.head} fill="currentColor" />
                  </g>
                )}
              </For>
              <Show when={preview()}>
                {(line) => (
                  <path
                    d={line().path}
                    fill="none"
                    stroke="var(--color-accent)"
                    stroke-width="2"
                    stroke-dasharray="5 4"
                  />
                )}
              </Show>
            </svg>
            <For each={order()}>
              {(id, i) => {
                const node = () => byId().get(id);
                const title = () =>
                  node()?.label || labels()[node()?.kind ?? 'code'];
                const selectedHere = () => selected() === id;
                onCleanup(() => cards.delete(id));
                return (
                  <div
                    class="routine-flow-node"
                    data-flow-node={id}
                    data-vertical={vertical()}
                    data-selected={selectedHere()}
                    data-moving={moving()?.id === id}
                    style={{
                      transform: place(id),
                      width: `${WIDTH}px`,
                      height: `${HEIGHT}px`,
                    }}
                  >
                    <button
                      type="button"
                      class="routine-flow-card"
                      ref={(el) => cards.set(id, el)}
                      data-flow-card={id}
                      aria-pressed={selectedHere()}
                      aria-describedby={helpId}
                      onFocus={() => {
                        if (!gesture) showCard(id);
                      }}
                      onClick={(e) => {
                        if (!e.detail) props.onSelect(id);
                      }}
                    >
                      <span class="routine-flow-eyebrow">
                        <span class="routine-flow-kind">
                          <Show
                            when={node()?.kind === 'agent'}
                            fallback={<Code />}
                          >
                            <Sparkle />
                          </Show>
                        </span>
                        {labels()[node()?.kind ?? 'code']}
                        <span class="routine-flow-number">
                          {String(i() + 1).padStart(2, '0')}
                        </span>
                      </span>
                      <span class="routine-flow-title">{title()}</span>
                      <Show when={node()?.status}>
                        <span
                          class="routine-flow-status"
                          data-tone={node()?.tone}
                        >
                          {node()?.status}
                        </span>
                      </Show>
                    </button>
                    <For each={['input', 'output'] as const}>
                      {(side) => (
                        <button
                          type="button"
                          class="routine-flow-port"
                          data-flow-port={side}
                          data-node-id={id}
                          disabled={orderLocked()}
                          aria-label={`${labels()[side]} · ${title()}`}
                          aria-pressed={
                            pending()?.id === id && pending()?.side === side
                          }
                          data-target={
                            !!pending() &&
                            pending()?.side !== side &&
                            pending()?.id !== id
                          }
                          onFocus={() => {
                            if (!gesture) showCard(id);
                          }}
                          onClick={async (e) => {
                            if (!e.detail) await connect({ id, side });
                          }}
                        >
                          <span />
                        </button>
                      )}
                    </For>
                  </div>
                );
              }}
            </For>
          </div>
        </Show>
      </div>
      <div id={helpId} class="routine-flow-help" aria-live="polite">
        <Show
          when={pending() && !orderLocked()}
          fallback={
            <span data-invalid={invalid()}>
              {invalid() ? labels().invalid : labels().help}
            </span>
          }
        >
          <span>{labels().connectHint}</span>
          <Button type="button" size="sm" variant="ghost" onClick={cancel}>
            {labels().cancel}
          </Button>
        </Show>
      </div>
    </section>
  );
}
