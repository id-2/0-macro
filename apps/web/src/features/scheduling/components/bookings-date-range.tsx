import { formatLocale, t } from '@app/lib/i18n';
import { MobileDrawer } from '@components/app/mobile/MobileDrawer';
import Calendar from '@icon/system/regular/calendar-blank.svg';
import CaretDown from '@icon/system/regular/caret-down.svg';
import { Popover } from '@kobalte/core/popover';
import { Button, DatePicker, selectTriggerClasses } from '@ui';
import { createSignal, Show } from 'solid-js';
import { Field } from './fields';

export function BookingsDateRange(props: {
  from: string;
  to: string;
  onChange: (from: string, to: string) => void;
  inline?: boolean;
}) {
  const [open, setOpen] = createSignal(false);
  const [from, setFrom] = createSignal(props.from);
  const [to, setTo] = createSignal(props.to);
  const [error, setError] = createSignal('');
  const format = (value: string) =>
    new Intl.DateTimeFormat(formatLocale(), {
      month: 'short',
      day: 'numeric',
      year: 'numeric',
      timeZone: 'UTC',
    }).format(new Date(`${value}T12:00:00Z`));
  const reset = () => {
    setFrom(props.from);
    setTo(props.to);
    setError('');
  };
  const changeOpen = (next: boolean) => {
    if (next) reset();
    setOpen(next);
  };
  const form = () => (
    <form
      aria-label={t('scheduling.bookingsDateRangeAria')}
      noValidate
      class="flex flex-col gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        const start = Date.parse(`${from()}T00:00:00Z`);
        const end = Date.parse(`${to()}T00:00:00Z`);
        if (!Number.isFinite(start) || !Number.isFinite(end)) {
          setError(t('scheduling.chooseStartEnd'));
          return;
        }
        if (start > end) {
          setError(t('scheduling.endAfterStart'));
          return;
        }
        props.onChange(from(), to());
        setError('');
        setOpen(false);
      }}
    >
      <Field label={t('scheduling.fromDate')}>
        <DatePicker
          aria-label={t('scheduling.fromDate')}
          required
          value={from()}
          max={to() || undefined}
          onChange={setFrom}
        />
      </Field>
      <Field label={t('scheduling.throughDate')}>
        <DatePicker
          aria-label={t('scheduling.throughDate')}
          required
          value={to()}
          min={from() || undefined}
          onChange={setTo}
        />
      </Field>
      <p class="text-xs text-ink-muted">
        {t('scheduling.browserTimeZoneHint')}
      </p>
      <Show when={error()}>
        <p role="alert" class="text-xs text-failure">
          {error()}
        </p>
      </Show>
      <div class="flex justify-end gap-2">
        <Show
          when={props.inline}
          fallback={
            <Button
              type="button"
              variant="ghost"
              size="md"
              onClick={() => {
                reset();
                setOpen(false);
              }}
            >
              {t('common.cancel')}
            </Button>
          }
        >
          <MobileDrawer.Close
            as={Button}
            type="button"
            aria-label={t('common.cancel')}
            variant="ghost"
            size="md"
            onClick={reset}
          >
            {t('common.cancel')}
          </MobileDrawer.Close>
        </Show>
        <Button type="submit" variant="secondary" size="md">
          {t('scheduling.applyDates')}
        </Button>
      </div>
    </form>
  );
  return (
    <Show
      when={props.inline}
      fallback={
        <Popover
          open={open()}
          onOpenChange={changeOpen}
          placement="bottom-end"
          gutter={8}
          modal={false}
        >
          <Popover.Trigger
            type="button"
            aria-label={t('scheduling.bookingsDateRangeAria')}
            class={selectTriggerClasses(
              'w-auto min-w-0 max-w-full text-sm font-normal touch:h-9'
            )}
          >
            <Calendar aria-hidden="true" class="size-4 shrink-0" />
            <span class="truncate">
              {format(props.from)} – {format(props.to)}
            </span>
            <CaretDown aria-hidden="true" class="size-3 shrink-0" />
          </Popover.Trigger>
          <Popover.Portal>
            <Popover.Content class="menu-surface z-action-menu w-72 max-w-[min(var(--kb-popper-content-available-width),calc(100vw-1rem))] max-h-[var(--kb-popper-content-available-height)] overflow-y-auto p-4 outline-none">
              <Popover.Title class="mb-4 text-sm font-medium">
                {t('scheduling.bookingsDateRangeAria')}
              </Popover.Title>
              {form()}
            </Popover.Content>
          </Popover.Portal>
        </Popover>
      }
    >
      <div class="px-4 py-3">{form()}</div>
    </Show>
  );
}
