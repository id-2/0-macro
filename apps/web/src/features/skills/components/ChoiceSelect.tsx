import { OptionSelect } from '@ui';

export type Choice = { value: string; label: string };

/** One value out of a list of names, in the skill forms. */
export function ChoiceSelect(props: {
  'aria-label': string;
  options: Choice[];
  value: string | undefined;
  placeholder?: string;
  disabled?: boolean;
  class?: string;
  onChange: (value: string) => void;
}) {
  return (
    <OptionSelect
      label={props['aria-label']}
      size="row"
      options={props.options}
      value={props.value}
      onChange={props.onChange}
      placeholder={props.placeholder}
      disabled={props.disabled}
      class={props.class}
    />
  );
}
