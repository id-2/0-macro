import { type TranslationKey, t } from '@app/lib/i18n';
import GearIcon from '@icon/system/regular/gear-six.svg';
import MinusIcon from '@icon/system/regular/minus.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import type {
  HomeWidgetTracking,
  HomeWidgetTrackingPatch,
} from '@service-auth/generated/schemas';
import { Button, Popover, ToggleSwitch } from '@ui';
import { createSignal, createUniqueId, For, Show } from 'solid-js';
import { HOME_WIDGET_META_MAP } from '../home-widget-catalog';
import type { HomeWidgetId } from '../types';

/** The fewest and the most rows the server lets a list have. */
const MIN_ROWS = 1;
const MAX_ROWS = 10;

export type WidgetPart = {
  label: TranslationKey;
  checked: boolean;
  onChange: (checked: boolean) => void;
};

function RowCount(props: { rows: number; onChange: (rows: number) => void }) {
  const id = createUniqueId();
  return (
    <div role="group" aria-labelledby={id} class="flex items-center gap-2">
      <span id={id} class="min-w-0 flex-1 text-sm text-ink">
        {t('homeWidgets.settingsRows')}
      </span>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={t('homeWidgets.settingsRowsFewer')}
        disabled={props.rows <= MIN_ROWS}
        onClick={() => props.onChange(props.rows - 1)}
      >
        <MinusIcon class="size-3.5" aria-hidden="true" />
      </Button>
      <output class="w-6 text-center text-sm tabular-nums text-ink">
        {props.rows}
      </output>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={t('homeWidgets.settingsRowsMore')}
        disabled={props.rows >= MAX_ROWS}
        onClick={() => props.onChange(props.rows + 1)}
      >
        <PlusIcon class="size-3.5" aria-hidden="true" />
      </Button>
    </div>
  );
}

/**
 * What one configurable widget shows, what may be remembered about both of
 * them, and the way to have an agent suggest a setup.
 */
export function WidgetSettings(props: {
  id: HomeWidgetId;
  parts: readonly WidgetPart[];
  rows: number;
  onRows: (rows: number) => void;
  tracking: HomeWidgetTracking;
  onTracking: (patch: HomeWidgetTrackingPatch) => void;
  /** The settings could not be read, so changing them is not offered. */
  unavailable?: boolean;
  onAskAgent?: () => void;
}) {
  const [open, setOpen] = createSignal(false);
  const name = () =>
    t('homeWidgets.settingsNamed', {
      title: t(HOME_WIDGET_META_MAP[props.id].title),
    });
  const tracking = (): WidgetPart[] => [
    {
      label: 'homeWidgets.trackingActions',
      checked: props.tracking.actions ?? false,
      onChange: (actions) => props.onTracking({ actions }),
    },
    {
      label: 'homeWidgets.trackingWorkspace',
      checked: props.tracking.workspace ?? false,
      onChange: (workspace) => props.onTracking({ workspace }),
    },
  ];
  const switches = (parts: readonly WidgetPart[]) => (
    <For each={parts.map((part) => part.label)}>
      {(label, index) => (
        <ToggleSwitch
          size="sm"
          class="flex w-full flex-row-reverse items-center justify-between gap-3 touch:min-h-9"
          label={t(label)}
          checked={parts[index()]?.checked ?? false}
          onChange={(checked) => parts[index()]?.onChange(checked)}
        />
      )}
    </For>
  );

  return (
    <Popover open={open()} onOpenChange={setOpen} placement="bottom-end">
      <Popover.Trigger
        as={Button}
        variant="ghost"
        size="icon-xs"
        aria-label={name()}
        data-testid={`${props.id}-settings`}
      >
        <GearIcon class="size-3.5" aria-hidden="true" />
      </Popover.Trigger>
      <Popover.Content class="w-80">
        <Popover.Title class="sr-only">{name()}</Popover.Title>
        <Show
          when={!props.unavailable}
          fallback={
            <Popover.Section>
              <p role="alert" class="text-sm text-ink">
                {t('homeWidgets.settingsUnavailable')}
              </p>
            </Popover.Section>
          }
        >
          <Popover.Section>
            <h3 class="text-xs text-ink-muted">
              {t('homeWidgets.settingsShow')}
            </h3>
            {switches(props.parts)}
            <RowCount rows={props.rows} onChange={props.onRows} />
          </Popover.Section>
          <Popover.Section>
            <h3 class="text-xs text-ink-muted">
              {t('homeWidgets.trackingTitle')}
            </h3>
            <p class="text-xs text-ink-muted">
              {t('homeWidgets.trackingPlaces')}
            </p>
            {switches(tracking())}
            <p class="text-xs text-ink-muted">
              {t('homeWidgets.trackingHelp')}
            </p>
          </Popover.Section>
        </Show>
        <Show when={props.onAskAgent}>
          {(askAgent) => (
            <Popover.Section>
              <Button
                variant="secondary"
                size="sm"
                fullWidth
                onClick={() => {
                  setOpen(false);
                  askAgent()();
                }}
              >
                {t('homeWidgets.askAgent')}
              </Button>
              <p class="text-xs text-ink-muted">
                {t('homeWidgets.askAgentHelp')}
              </p>
            </Popover.Section>
          )}
        </Show>
      </Popover.Content>
    </Popover>
  );
}
