import { t } from '@app/lib/i18n';
import {
  OptionSelect,
  type OptionSelectOption,
} from '@ui/components/OptionSelect';

/** Compact app-native choice control for view configuration. */
export function ViewSelect<Value extends string>(props: {
  label: string;
  value: Value | undefined;
  options: OptionSelectOption<Value>[];
  onChange: (value: Value) => void;
  placeholder?: string;
  disabled?: boolean;
  class?: string;
}) {
  return (
    <OptionSelect
      label={props.label}
      size="row"
      options={props.options}
      value={props.value}
      onChange={props.onChange}
      placeholder={props.placeholder ?? t('databaseView.choosePlaceholder')}
      disabled={props.disabled}
      class={props.class ?? 'flex-1'}
    />
  );
}
