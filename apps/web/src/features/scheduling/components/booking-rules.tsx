import { t } from '@app/lib/i18n';
import { createUniqueId, type JSX } from 'solid-js';
import { MINUTE_UNITS } from '../core/booking-units';
import type { EventType, EventValidationIssue } from '../core/types';
import { BookingFieldInfo } from './booking-field-info';
import { BookingRange } from './booking-range';
import { BookingRulePresets } from './booking-rule-value';
import { BookingValueInput } from './booking-value-input';

const BUFFER_UNITS = MINUTE_UNITS.slice(0, 1);

function RuleLabel(props: {
  label: string;
  description: string;
  children?: JSX.Element;
}) {
  return (
    <div class="flex min-w-0 items-center gap-1.5">
      <span class="text-sm font-normal text-ink-muted">{props.label}</span>
      <BookingFieldInfo label={props.label} description={props.description} />
      {props.children}
    </div>
  );
}

export function BookingRules(props: {
  draft: EventType;
  disabled: boolean;
  onUpdate: <K extends keyof EventType>(key: K, value: EventType[K]) => void;
  issues?: EventValidationIssue[];
  onBuffers: (before: number, after: number) => void;
  onDailyLimitEnabled: (enabled: boolean) => void;
}) {
  const beforeId = createUniqueId();
  const afterId = createUniqueId();
  const error = (field: EventValidationIssue['field']) =>
    props.issues?.find((issue) => issue.field === field)?.message;
  const update = <K extends keyof EventType>(key: K, value: EventType[K]) => {
    if (!props.disabled) props.onUpdate(key, value);
  };
  const before = (value: number) => {
    if (!props.disabled) props.onBuffers(value, props.draft.afterMinutes);
  };
  const after = (value: number) => {
    if (!props.disabled) props.onBuffers(props.draft.beforeMinutes, value);
  };
  return (
    <fieldset
      disabled={props.disabled}
      class="flex min-w-0 flex-col gap-8"
      data-booking-rules-visual
      onKeyDown={(event) => {
        // Exact-value editing never advances or saves the enclosing form on Enter.
        if (event.key === 'Enter' && event.target instanceof HTMLInputElement) {
          event.preventDefault();
          event.stopPropagation();
        }
      }}
    >
      <legend class="sr-only">{t('scheduling.rulesLegend')}</legend>
      <BookingRange
        draft={props.draft}
        disabled={props.disabled}
        issues={props.issues}
        onUpdate={props.onUpdate}
      />
      <section
        aria-label={t('scheduling.frequencySection')}
        class="flex min-w-0 flex-col gap-8"
      >
        <div
          role="group"
          aria-label={t('scheduling.intervalLabel')}
          class="flex min-w-0 flex-col gap-2"
        >
          <RuleLabel
            label={t('scheduling.intervalLabel')}
            description={t('scheduling.intervalDescription')}
          />
          <BookingRulePresets
            label={t('scheduling.intervalLabel')}
            value={props.draft.intervalMinutes}
            min={5}
            max={480}
            units={BUFFER_UNITS}
            disabled={props.disabled}
            error={error('intervalMinutes')}
            presets={[5, 10, 15, 20, 30, 45, 60].map((value) => ({
              value,
              label: t('scheduling.minutesPreset', { value }),
            }))}
            onChange={(value) => update('intervalMinutes', value)}
          />
        </div>
        <div
          role="group"
          aria-label={t('scheduling.dailyLimitLabel')}
          class="flex min-w-0 flex-col gap-2"
        >
          <RuleLabel
            label={t('scheduling.dailyLimitLabel')}
            description={t('scheduling.dailyLimitDescription')}
          />
          <BookingRulePresets
            label={t('scheduling.dailyLimitLabel')}
            value={props.draft.dailyLimit ?? 0}
            min={0}
            max={100}
            units={[
              {
                id: 'bookings',
                get label() {
                  return t('scheduling.unitBookings');
                },
                get short() {
                  return t('scheduling.unitBookingsShort');
                },
                factor: 1,
              },
            ]}
            disabled={props.disabled}
            error={error('dailyLimit')}
            presets={[
              { value: 0, label: t('scheduling.noLimit') },
              ...[1, 3, 5, 10, 20].map((value) => ({
                value,
                label: String(value),
              })),
            ]}
            onChange={(value) => {
              if (props.disabled) return;
              if (value === 0) props.onDailyLimitEnabled(false);
              else props.onUpdate('dailyLimit', value);
            }}
          />
        </div>
      </section>
      <section
        aria-label={t('scheduling.buffersLabel')}
        class="flex min-w-0 flex-col gap-3"
      >
        <RuleLabel
          label={t('scheduling.buffersLabel')}
          description={t('scheduling.buffersDescription')}
        />
        <div class="grid min-w-0 grid-cols-2 gap-x-6 gap-y-4 sm:gap-x-8">
          <div class="flex min-w-0 flex-col gap-1.5">
            <label for={beforeId} class="text-sm font-normal text-ink-muted">
              {t('scheduling.beforeMeeting')}
            </label>
            <BookingValueInput
              label={t('scheduling.beforeMeeting')}
              inputId={beforeId}
              value={props.draft.beforeMinutes}
              min={0}
              max={10080}
              units={BUFFER_UNITS}
              compact
              disabled={props.disabled}
              error={error('beforeMinutes')}
              onChange={before}
            />
          </div>
          <div class="flex min-w-0 flex-col gap-1.5">
            <label for={afterId} class="text-sm font-normal text-ink-muted">
              {t('scheduling.afterMeeting')}
            </label>
            <BookingValueInput
              label={t('scheduling.afterMeeting')}
              inputId={afterId}
              value={props.draft.afterMinutes}
              min={0}
              max={10080}
              units={BUFFER_UNITS}
              compact
              disabled={props.disabled}
              error={error('afterMinutes')}
              onChange={after}
            />
          </div>
        </div>
      </section>
    </fieldset>
  );
}
