import { t } from '@app/lib/i18n';
import ArrowLeftIcon from '@icon/system/regular/arrow-left.svg';
import ArrowRightIcon from '@icon/system/regular/arrow-right.svg';
import DragIcon from '@icon/system/regular/dots-six-vertical.svg';
import EyeSlashIcon from '@icon/system/regular/eye-slash.svg';
import { Button, Checkbox, cn } from '@ui';
import { For, Show } from 'solid-js';
import {
  HOME_WIDGET_CATALOG,
  HOME_WIDGET_META_MAP,
  HOME_WIDGET_SPANS,
} from './home-widget-catalog';
import type { HomeWidgetId, HomeWidgetSpan } from './types';

const SPAN_LABEL = {
  '1/3': 'home.widthThird',
  '1/2': 'home.widthHalf',
  '2/3': 'home.widthTwoThirds',
  full: 'home.widthFull',
} as const;

export const widgetTitle = (id: HomeWidgetId) => t(HOME_WIDGET_META_MAP[id].title);

/** Every widget Home has, each with whether it is shown. */
export function WidgetCatalog(props: {
  shown: readonly HomeWidgetId[];
  onToggle: (id: HomeWidgetId, enabled: boolean) => void;
}) {
  return (
    <fieldset data-testid="widget-catalog" class="min-w-0">
      <legend class="mb-1.5 text-xs text-ink-muted">
        {t('home.catalogHelp')}
      </legend>
      <div class="flex flex-wrap gap-x-4 gap-y-2">
        <For each={HOME_WIDGET_CATALOG}>
          {(meta) => (
            <Checkbox
              checked={props.shown.includes(meta.id)}
              onChange={(checked: boolean) =>
                props.onToggle(meta.id, checked)
              }
              class="flex min-h-6 items-center gap-2 text-sm text-ink touch:min-h-9"
            >
              <Checkbox.Input />
              <Checkbox.Control>
                <Checkbox.Indicator />
              </Checkbox.Control>
              <Checkbox.Label>{t(meta.title)}</Checkbox.Label>
            </Checkbox>
          )}
        </For>
      </div>
    </fieldset>
  );
}

/** A widget's bar while Home is arranged: place, width and visibility. */
export function WidgetControls(props: {
  id: HomeWidgetId;
  span: HomeWidgetSpan;
  first: boolean;
  last: boolean;
  onMove: (step: -1 | 1) => void;
  onSpan: (span: HomeWidgetSpan) => void;
  onHide: () => void;
  /** The bar can be dragged by hand. */
  draggable?: boolean;
  /** Offer widths in a narrow container too: this is not Home itself. */
  alwaysWidths?: boolean;
}) {
  const title = () => widgetTitle(props.id);
  let earlier!: HTMLButtonElement;
  let later!: HTMLButtonElement;
  /** Moving a widget moves its buttons, and an element that moves loses focus. */
  const move = (step: -1 | 1) => {
    props.onMove(step);
    queueMicrotask(() => {
      const pressed = step === -1 ? earlier : later;
      const other = step === -1 ? later : earlier;
      (pressed.disabled ? other : pressed).focus();
    });
  };

  return (
    <div class="mb-1.5 flex flex-wrap items-center gap-1.5 rounded-xl border border-dashed border-edge bg-panel px-2 py-1.5">
      <Show when={props.draggable}>
        <DragIcon
          class="size-4 shrink-0 cursor-grab text-ink-muted touch:hidden"
          aria-hidden="true"
        />
      </Show>
      <span class="min-w-0 flex-1 basis-24 text-xs font-medium text-ink wrap-break-word">
        {title()}
      </span>
      <Button
        ref={earlier}
        variant="ghost"
        size="icon-xs"
        disabled={props.first}
        aria-label={t('home.moveEarlier', { title: title() })}
        tooltip={t('home.moveEarlier', { title: title() })}
        onClick={() => move(-1)}
      >
        <ArrowLeftIcon class="size-4" />
      </Button>
      <Button
        ref={later}
        variant="ghost"
        size="icon-xs"
        disabled={props.last}
        aria-label={t('home.moveLater', { title: title() })}
        tooltip={t('home.moveLater', { title: title() })}
        onClick={() => move(1)}
      >
        <ArrowRightIcon class="size-4" />
      </Button>
      <Button
        variant="ghost"
        size="xs"
        aria-label={t('home.hideWidgetNamed', { title: title() })}
        onClick={() => props.onHide()}
      >
        <EyeSlashIcon class="size-4" />
        {t('home.hideWidget')}
      </Button>
      {/* One column has a single width, so the choice shows where it applies. */}
      <div
        role="group"
        aria-label={t('home.widthLabel', { title: title() })}
        class={cn(
          'basis-full flex-wrap gap-1',
          props.alwaysWidths ? 'flex' : 'hidden @3xl/home:flex'
        )}
      >
        <For each={HOME_WIDGET_SPANS}>
          {(span) => (
            <Button
              variant="ghost"
              size="xs"
              aria-pressed={props.span === span}
              onClick={() => props.onSpan(span)}
            >
              {t(SPAN_LABEL[span])}
            </Button>
          )}
        </For>
      </div>
    </div>
  );
}
