import {
  OptionSelect,
  type OptionSelectProps,
} from '@ui/components/OptionSelect';
import { splitProps } from 'solid-js';

type OwnerSelectProps<Value extends string> = Omit<
  OptionSelectProps<Value>,
  'id' | 'size' | 'trigger'
> & {
  /** Names the list for screen readers where its visible label is too short. */
  name?: string;
  /** The label stands before the list, as in a toolbar. */
  inline?: boolean;
};

/** A list with one choice under its visible label, for the console's forms. */
export function OwnerSelect<Value extends string>(
  props: OwnerSelectProps<Value>
) {
  const [local, rest] = splitProps(props, ['label', 'name', 'inline']);
  return (
    <label class={local.inline ? 'owner-interval' : undefined}>
      {local.label}
      <OptionSelect {...rest} label={local.name ?? local.label} size="row" />
    </label>
  );
}

/** Options from the `[value, label]` pairs the console keeps its names in. */
export function pairOptions<Value extends string>(
  pairs: readonly (readonly [value: Value, label: string])[]
) {
  return pairs.map(([value, label]) => ({ value, label }));
}
