/**
 * The presentation editor's dialog controls (Print, Export as pictures,
 * Header & Footer, Slide Size), built from the design system's checkbox,
 * radio group and select so they match the rest of the app.
 */

import { Checkbox } from '@ui/components/Checkbox';
import { OptionSelect } from '@ui/components/OptionSelect';
import { RadioGroup } from '@ui/components/RadioGroup';
import { cn } from '@ui/utils/classname';
import type { JSX } from 'solid-js';

export function DialogCheckbox(props: {
  label: JSX.Element;
  checked: boolean;
  disabled?: boolean;
  testId?: string;
  onChange: (checked: boolean) => void;
}) {
  return (
    <Checkbox
      size="sm"
      class="flex items-center gap-2 self-start text-ink text-sm"
      checked={props.checked}
      disabled={props.disabled}
      data-testid={props.testId}
      onChange={props.onChange}
    >
      <Checkbox.Control />
      <Checkbox.Label>{props.label}</Checkbox.Label>
    </Checkbox>
  );
}

/** One choice among the `DialogRadio` items inside it. */
export function DialogRadioGroup(props: {
  label: string;
  value: string;
  disabled?: boolean;
  class?: string;
  onChange: (value: string) => void;
  children: JSX.Element;
}) {
  return (
    <RadioGroup
      size="sm"
      aria-label={props.label}
      class={cn('flex flex-col gap-1.5 text-ink text-sm', props.class)}
      value={props.value}
      disabled={props.disabled}
      onChange={props.onChange}
    >
      {props.children}
    </RadioGroup>
  );
}

export function DialogRadio(props: {
  value: string;
  label: JSX.Element;
  disabled?: boolean;
  testId?: string;
  /** Shown after the label, such as the field a choice needs. */
  children?: JSX.Element;
}) {
  return (
    <RadioGroup.Item
      value={props.value}
      disabled={props.disabled}
      class="flex items-center gap-2 self-start"
      data-testid={props.testId}
    >
      <RadioGroup.ItemControl />
      <RadioGroup.ItemLabel>{props.label}</RadioGroup.ItemLabel>
      {props.children}
    </RadioGroup.Item>
  );
}

export interface DialogOption {
  value: string;
  label: string;
}

export function DialogSelect(props: {
  label: string;
  options: DialogOption[];
  value: string;
  disabled?: boolean;
  testId?: string;
  class?: string;
  onChange: (value: string) => void;
}) {
  const known = () => props.options.some((o) => o.value === props.value);
  return (
    <OptionSelect
      label={props.label}
      testId={props.testId}
      size="row"
      class={props.class}
      options={props.options}
      value={known() ? props.value : props.options[0]?.value}
      disabled={props.disabled}
      onChange={props.onChange}
    />
  );
}
