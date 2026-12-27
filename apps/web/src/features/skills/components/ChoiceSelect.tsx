import CaretDownIcon from '@icon/system/regular/caret-down.svg';
import CheckIcon from '@icon/system/regular/check.svg';
import type { CollectionNode } from '@kobalte/core';
import { cn, Select } from '@ui';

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
  const selected = () =>
    props.options.find(({ value }) => value === props.value) ?? null;
  return (
    <Select<Choice>
      options={props.options}
      value={selected()}
      onChange={(choice: Choice | null) => {
        if (choice) props.onChange(choice.value);
      }}
      optionValue="value"
      optionTextValue="label"
      placeholder={props.placeholder}
      disabled={props.disabled}
      gutter={4}
      class="min-w-0"
      itemComponent={(item: { item: CollectionNode<Choice> }) => (
        <Select.Item
          item={item.item}
          class="flex items-center justify-between gap-3 rounded-md px-2 py-1.5 text-xs outline-none data-highlighted:bg-hover touch:min-h-11"
        >
          <Select.ItemLabel class="wrap-anywhere">
            {item.item.rawValue.label}
          </Select.ItemLabel>
          <Select.ItemIndicator>
            <CheckIcon class="size-3" />
          </Select.ItemIndicator>
        </Select.Item>
      )}
    >
      <Select.Trigger
        aria-label={props['aria-label']}
        class={cn(
          'flex min-h-8 w-full items-center justify-between gap-2 rounded-2xl border border-edge-muted bg-control px-3 py-1 text-left text-xs text-ink outline-none hover:bg-hover keyboard:focus-visible:ring-2 keyboard:focus-visible:ring-edge-focus touch:min-h-11',
          props.class
        )}
      >
        <Select.Value<Choice> class="min-w-0 wrap-anywhere data-placeholder-shown:text-ink-placeholder">
          {(state) => state.selectedOption().label}
        </Select.Value>
        <CaretDownIcon class="size-3 shrink-0 text-ink-subtle" />
      </Select.Trigger>
      <Select.Content class="max-h-72">
        <Select.Listbox />
      </Select.Content>
    </Select>
  );
}
