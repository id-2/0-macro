import 'maplibre-gl/dist/maplibre-gl.css';
import { liveThemeMode } from '@app/features/theme/signals/themeSignals';
import { formatLocale, t } from '@app/lib/i18n';
import MapPin from '@icon/system/regular/map-pin.svg';
import { Key } from '@solid-primitives/keyed';
import { Button } from '@ui';
import { Map as MapLibre, NavigationControl, setWorkerUrl } from 'maplibre-gl';
import mapWorkerUrl from 'maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url';
import {
  createEffect,
  createMemo,
  createSignal,
  on,
  onCleanup,
  onMount,
  Show,
} from 'solid-js';
import { BlockCard } from './BlockCard';
import type { LayoutProps } from './BlockLayouts';
import {
  groupPins,
  PIN_SPACING,
  type Pin,
  type PlacedRow,
  placeBounds,
} from './block-places';

setWorkerUrl(mapWorkerUrl);

/**
 * OpenFreeMap serves these free of charge without a key, also to commercial
 * apps. The map credits it and OpenStreetMap, as their licenses require.
 */
const MAP_STYLES = {
  light: 'https://tiles.openfreemap.org/styles/liberty',
  dark: 'https://tiles.openfreemap.org/styles/dark',
};
/** The closest a map zooms by itself, and at all. */
const FIT_ZOOM = 14;
/** Keeps the outermost pins clear of the zoom buttons. */
const FIT_PADDING = 60;
const MAX_ZOOM = 19;

/** Blocks as pins on a map of the world. */
export function BlockMap(props: LayoutProps & { points: PlacedRow[] }) {
  let container!: HTMLDivElement;
  const [map, setMap] = createSignal<MapLibre>();
  const [problem, setProblem] = createSignal<'unsupported' | 'background'>();
  // Pins keep their groups while the map zooms and regroup when it stops.
  const [zoom, setZoom] = createSignal(0);
  const [camera, setCamera] = createSignal(0);
  const [selected, setSelected] = createSignal<ReadonlySet<string>>(new Set());

  function fit(target: MapLibre, points: readonly PlacedRow[], close: number) {
    if (!points.length) return;
    target.fitBounds(placeBounds(points), {
      padding: FIT_PADDING,
      maxZoom: close,
    });
  }

  onMount(() => {
    let next: MapLibre;
    try {
      next = new MapLibre({
        container,
        style: MAP_STYLES[liveThemeMode()],
        maxZoom: MAX_ZOOM,
        renderWorldCopies: false,
        dragRotate: false,
        pitchWithRotate: false,
        touchPitch: false,
        attributionControl: { compact: false },
        ...(props.points.length
          ? {
              bounds: placeBounds(props.points),
              fitBoundsOptions: { padding: FIT_PADDING, maxZoom: FIT_ZOOM },
            }
          : {}),
        locale: {
          'Map.Title': t('markdownEditor.viewMap'),
          'NavigationControl.ZoomIn': t('markdownEditor.viewMapZoomIn'),
          'NavigationControl.ZoomOut': t('markdownEditor.viewMapZoomOut'),
        },
      });
    } catch (error) {
      // The library throws when the browser cannot draw with WebGL 2.
      console.warn('The map cannot be drawn here', error);
      setProblem('unsupported');
      return;
    }
    next.touchZoomRotate.disableRotation();
    next.keyboard.disableRotation();
    next.addControl(new NavigationControl({ showCompass: false }));
    next.on('move', () => setCamera((count) => count + 1));
    next.on('zoomend', () => setZoom(next.getZoom()));
    next.on('error', (event) => {
      // One missing tile leaves the rest of the background usable.
      if (!('tile' in event) && !next.isStyleLoaded()) setProblem('background');
    });
    next.on('styledata', () => setProblem(undefined));
    setZoom(next.getZoom());
    setMap(next);
    onCleanup(() => next.remove());
  });
  createEffect(
    on(liveThemeMode, (mode) => map()?.setStyle(MAP_STYLES[mode]), {
      defer: true,
    })
  );
  // The first point added to an empty map brings it into view.
  createEffect(
    on(
      () => props.points.length > 0,
      (some) => {
        const target = map();
        if (some && target) fit(target, props.points, FIT_ZOOM);
      },
      { defer: true }
    )
  );

  const pins = createMemo(() => groupPins(props.points, zoom()));
  // Pins stand at least their size apart, so the pane bounds how many show.
  const visible = createMemo(() => {
    camera();
    const target = map();
    if (!target) return [];
    const { clientWidth: width, clientHeight: height } = container;
    return pins().flatMap((pin) => {
      const { x, y } = target.project([pin.lng, pin.lat]);
      return x > -PIN_SPACING &&
        y > -PIN_SPACING &&
        x < width + PIN_SPACING &&
        y < height + PIN_SPACING
        ? [{ pin, key: pin.key, x, y }]
        : [];
    });
  });
  const chosen = createMemo(() =>
    props.points.filter(({ row }) => selected().has(row.key))
  );

  function choose(pin: Pin) {
    const target = map();
    const [first, ...rest] = pin.members;
    const apart = rest.some((p) => p.lat !== first.lat || p.lng !== first.lng);
    // In a small pane the closest view of them all may still not split them.
    const closer = target?.cameraForBounds(placeBounds(pin.members), {
      padding: FIT_PADDING,
      maxZoom: MAX_ZOOM,
    })?.zoom;
    if (
      target &&
      apart &&
      closer !== undefined &&
      closer > target.getZoom() &&
      groupPins(pin.members, closer).length > 1
    ) {
      fit(target, pin.members, MAX_ZOOM);
      return;
    }
    setSelected(new Set(pin.members.map(({ row }) => row.key)));
  }
  const name = (pin: Pin) =>
    pin.members.length > 1
      ? t('markdownEditor.viewMapGroup', { count: pin.members.length })
      : pin.members[0].row.text || t('markdownEditor.emptyBlock');

  return (
    <div class="flex min-h-0 grow flex-col">
      <Show when={problem()}>
        {(kind) => (
          <p role="status" class="shrink-0 px-3 py-2 text-xs text-ink-muted">
            {kind() === 'unsupported'
              ? t('markdownEditor.viewMapUnsupported')
              : t('markdownEditor.viewMapOffline')}
          </p>
        )}
      </Show>
      <div class="relative min-h-40 grow overflow-hidden">
        {/* The credit is a license term, so it follows the theme to stay
            legible; the library's own colors assume a light page. */}
        <div
          ref={container}
          class="size-full [&_.maplibregl-ctrl-attrib]:bg-surface! [&_.maplibregl-ctrl-attrib]:text-ink-muted! [&_.maplibregl-ctrl-attrib_a]:text-ink-muted!"
        />
        <ul class="pointer-events-none absolute inset-0 overflow-hidden">
          <Key each={visible()} by="key">
            {(item) => (
              <li
                class="absolute top-0 left-0 size-0"
                style={{
                  transform: `translate(${item().x}px, ${item().y}px)`,
                }}
              >
                <button
                  type="button"
                  aria-label={name(item().pin)}
                  title={name(item().pin)}
                  class="pointer-events-auto absolute flex h-8 min-w-8 -translate-1/2 items-center justify-center rounded-full border border-edge-muted bg-surface px-1 text-xs font-medium text-ink shadow-sm tabular-nums"
                  classList={{
                    'ring-2 ring-accent': item().pin.members.some(({ row }) =>
                      selected().has(row.key)
                    ),
                  }}
                  onClick={() => choose(item().pin)}
                >
                  <Show
                    when={item().pin.members.length > 1}
                    fallback={<MapPin class="size-4" />}
                  >
                    {item().pin.members.length.toLocaleString(formatLocale())}
                  </Show>
                </button>
              </li>
            )}
          </Key>
        </ul>
      </div>
      <Show when={chosen().length}>
        <div class="flex max-h-1/2 shrink-0 flex-col gap-2 overflow-y-auto border-t border-edge-muted p-3">
          <div class="flex justify-end">
            <Button
              size="sm"
              variant="ghost"
              onClick={() => setSelected(new Set())}
            >
              {t('common.close')}
            </Button>
          </div>
          <div class="grid grid-cols-[repeat(auto-fill,minmax(min(100%,15rem),1fr))] gap-3">
            <Key each={chosen()} by={({ row }) => row.key}>
              {(point) => (
                <BlockCard
                  row={point().row}
                  onOpen={props.onOpen}
                  onEdit={props.onEdit}
                />
              )}
            </Key>
          </div>
        </div>
      </Show>
    </div>
  );
}
