import { t } from '@app/lib/i18n';
import CalendarBlank from '@icon/system/regular/calendar-blank.svg';
import { AvailabilityFieldRow } from './availability-field-row';
import { Field, TextInput } from './fields';

export function AvailabilityScheduleTitle(props: {
  name: string;
  error?: string;
  disabled: boolean;
  onChange: (name: string) => void;
}) {
  return (
    <AvailabilityFieldRow icon={<CalendarBlank />} align="center">
<<<<<<< HEAD
      <TextInput
        aria-label={t('scheduling.scheduleName')}
        placeholder={t('scheduling.scheduleName')}
        class="h-auto min-w-0 rounded-md border-transparent bg-transparent px-0 py-0.5 text-2xl font-semibold shadow-none focus-visible:border-transparent"
        required
        maxLength={100}
        value={props.name}
        disabled={props.disabled}
        onInput={(event) => props.onChange(event.currentTarget.value)}
      />
||||||| 969dd62ca1
      <TextInput
        aria-label="Schedule name"
        placeholder="Schedule name"
        class="h-auto min-w-0 rounded-md border-transparent bg-transparent px-0 py-0.5 text-2xl font-semibold shadow-none focus-visible:border-transparent"
        required
        maxLength={100}
        value={props.name}
        disabled={props.disabled}
        onInput={(event) => props.onChange(event.currentTarget.value)}
      />
=======
      <Field label="Schedule name" labelClass="sr-only" error={props.error}>
        <TextInput
          placeholder="Schedule name"
          class="h-auto min-w-0 rounded-md border-transparent bg-transparent px-0 py-0.5 text-2xl font-semibold shadow-none focus-visible:border-transparent"
          required
          maxLength={100}
          value={props.name}
          disabled={props.disabled}
          onInput={(event) => props.onChange(event.currentTarget.value)}
        />
      </Field>
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    </AvailabilityFieldRow>
  );
}
