import { OptionSelect } from '@ui';

type SettingsOption = { id: string; name: string };

/** `OptionSelect` for settings rows, whose options are named entities. */
export function SettingsSelect(props: {
  label: string;
  options: SettingsOption[];
  value?: string | null;
  onChange: (id: string) => void;
  disabled?: boolean;
  placeholder?: string;
  class?: string;
}) {
  return (
    <OptionSelect
      label={props.label}
      options={props.options.map(({ id, name }) => ({
        value: id,
        label: name,
      }))}
      value={props.value}
      onChange={props.onChange}
      disabled={props.disabled}
      placeholder={props.placeholder}
      class={props.class ?? 'w-full'}
    />
  );
}
