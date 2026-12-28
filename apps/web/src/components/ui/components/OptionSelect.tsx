import {
  type ComponentProps,
  createMemo,
  createSignal,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import { cn } from '../utils/classname';
import { addCtrlJKMenuNavigation } from '../utils/menuKeyboardNavigation';
import { createVariants } from '../utils/variants';
import { Button } from './Button';
import { Select, SelectFieldTrigger } from './Select';
import { Tooltip } from './Tooltip';

export type OptionSelectOption<Value extends string = string> = {
  /** May be empty, for a choice such as "All" or "None". */
  value: Value;
  label: string;
  disabled?: boolean;
};

/** The heights and text sizes of the `Input` sizes with the same names. */
const fieldTriggerStyles = createVariants(
  'min-w-0 text-ink disabled:cursor-not-allowed disabled:opacity-50 touch:min-h-9',
  {
    size: {
      sm: 'h-6 px-2.5 text-xs',
      row: 'px-3 text-sm',
      md: 'px-3 text-base',
    },
  },
  { size: 'md' }
);

export type OptionSelectProps<Value extends string = string> = {
  /** The accessible name; a screen reader hears it before the chosen label. */
  label: string;
  options: readonly OptionSelectOption<Value>[];
  /** A value outside `options` shows the placeholder. */
  value: Value | null | undefined;
  /** Runs only for a different value, never for the one already chosen. */
  onChange: (value: Value) => void;
  /** Shown while nothing is chosen, for example "Mixed". */
  placeholder?: string;
  disabled?: boolean;
  /** `field` sits among inputs, `button` among buttons. */
  trigger?: 'field' | 'button';
  /** Of the field: `sm` in a dense inspector, `row` beside `md` buttons. */
  size?: 'sm' | 'row' | 'md';
  /** Draws an option before its label, in the list and on the button. */
  icon?: (value: Value) => JSX.Element;
  /** Levels deeper than usual, for a select inside a menu or popover. */
  depthOffset?: number;
  /** The button's id, for a visible `<label for>`. */
  id?: string;
  describedBy?: string;
  invalid?: boolean;
  required?: boolean;
  testId?: string;
  ref?: (element: HTMLButtonElement) => void;
  /** Width and placement in the caller's layout. */
  class?: string;
};

function sameOptions(
  a: readonly OptionSelectOption[],
  b: readonly OptionSelectOption[]
) {
  return (
    a.length === b.length &&
    a.every((option, index) => {
      const other = b[index];
      return (
        option.value === other?.value &&
        option.label === other.label &&
        !!option.disabled === !!other.disabled
      );
    })
  );
}

/** A button that shows one chosen value and opens the list to change it.
 *
 * Use it wherever a person picks one value from a fixed list, in place of a
 * native `<select>` or a private wrapper over `Select`. The button, caret,
 * check mark, keyboard, and touch rows are then the same on every screen. A
 * label too long for the button shows whole in a tooltip.
 *
 * @do Pass `label` even beside a visible label: it is the accessible name.
 * @do Pick `size` to match the inputs in the same row.
 * @do Give "All" or "None" its own option, with an empty `value`.
 * @dont Do not use it for actions; those belong in a `Dropdown`.
 * @dont Do not use it for hundreds of rows, such as time zones; give those a
 *   list with search.
 */
export function OptionSelect<Value extends string>(
  props: OptionSelectProps<Value>
) {
  type Option = OptionSelectOption<Value>;
  // A new array with the same contents makes Kobalte assert its value again
  // and call onChange, so the list keeps its identity while its contents do.
  const options = createMemo(() => [...props.options], undefined, {
    equals: sameOptions,
  });
  const selected = () =>
    options().find((option) => option.value === props.value) ?? null;
  const [open, setOpen] = createSignal(false);
  let shownLabel: HTMLElement | undefined;

  function listKeyDown(event: KeyboardEvent) {
    // The list is portaled, but Solid still bubbles its events to the panel
    // around the select, whose own Escape would close that too.
    event.stopPropagation();
    // The portal is last in the page, so Tab would leave the page with the
    // list still open. Closing puts focus back on the button.
    if (event.key === 'Tab') {
      event.preventDefault();
      setOpen(false);
    }
  }

  const optionIcon = (option: Option) => (
    <Show when={props.icon}>
      {(icon) => (
        <span class="flex shrink-0 items-center" aria-hidden="true">
          {icon()(option.value)}
        </span>
      )}
    </Show>
  );

  // The trigger is the tooltip's too, so keyboard focus shows a cut label.
  const fieldTrigger = (
    triggerProps: ComponentProps<typeof SelectFieldTrigger>
  ) => (
    <Tooltip.Trigger
      {...triggerProps}
      as={SelectFieldTrigger}
      class={fieldTriggerStyles({ size: props.size })}
    />
  );
  const buttonTrigger = (triggerProps: ComponentProps<typeof Button>) => (
    <Tooltip.Trigger {...triggerProps} as={Button} class="max-w-full min-w-0" />
  );

  return (
    <Tooltip.Root measureTarget={() => shownLabel}>
      <Select<Option>
        class={cn('min-w-0', props.class)}
        open={open()}
        onOpenChange={setOpen}
        options={options()}
        // Kobalte reads an empty key as no key.
        optionValue={(option) => `value:${option.value}`}
        optionTextValue="label"
        optionDisabled="disabled"
        value={selected()}
        onChange={(option) => {
          if (option && option.value !== props.value)
            props.onChange(option.value);
        }}
        placeholder={props.placeholder ?? '—'}
        disabled={props.disabled}
        required={props.required}
        validationState={props.invalid ? 'invalid' : undefined}
        disallowEmptySelection
        itemComponent={(item) => (
          <Select.Item item={item.item} class="touch:min-h-11">
            <span class="flex min-w-0 flex-1 items-center gap-2">
              {optionIcon(item.item.rawValue)}
              <Select.ItemLabel class="whitespace-normal wrap-anywhere">
                {item.item.rawValue.label}
              </Select.ItemLabel>
            </span>
            <Select.ItemIndicator />
          </Select.Item>
        )}
      >
        <Select.Trigger
          as={props.trigger === 'button' ? buttonTrigger : fieldTrigger}
          ref={(element: HTMLButtonElement) => props.ref?.(element)}
          id={props.id}
          aria-label={props.label}
          aria-describedby={props.describedBy}
          aria-invalid={props.invalid || undefined}
          data-testid={props.testId}
        >
          <Show when={selected()}>{(option) => optionIcon(option())}</Show>
          <Select.Value<Option>
            class="data-placeholder-shown:text-ink-placeholder"
            ref={(element: HTMLElement) => {
              shownLabel = element;
            }}
          >
            {(state) => state.selectedOption().label}
          </Select.Value>
          <Select.Icon />
        </Select.Trigger>
        <Select.Content
          portalScope="local"
          depthOffset={props.depthOffset}
          // Typing here finds an option, so it must not run an app hotkey.
          data-owns-keyboard
          class="max-h-[min(20rem,var(--kb-popper-content-available-height))] max-w-[min(24rem,calc(100vw-1rem))]"
        >
          <Select.Listbox
            ref={(element) => onCleanup(addCtrlJKMenuNavigation(element))}
            onKeyDown={listKeyDown}
          />
        </Select.Content>
      </Select>
      <Tooltip.Portal>
        <Tooltip.Content>
          <div class="text-xs">{selected()?.label}</div>
        </Tooltip.Content>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}
