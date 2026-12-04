import { cn } from '@ui/utils/classname';
import { type JSX, onCleanup, onMount, Show, splitProps } from 'solid-js';

export function FormInput(props: {
  id: string;
  type?: string;
  placeholder?: string;
  required?: boolean;
  value: string;
  autoFocus?: boolean;
  autocomplete?: string;
  suffix?: string;
  'aria-label'?: string;
  'aria-describedby'?: string;
  onInput: (value: string) => void;
}) {
  let inputEl: HTMLInputElement | undefined;
  onMount(() => {
    if (props.autoFocus === false) return;
    let cancelled = false;
    onCleanup(() => {
      cancelled = true;
    });
    // The Stepper's outin Transition resolves this step's JSX (firing onMount)
    // before attaching it to the document, so the input is still detached
    // here. Poll until it's connected, then focus.
    const focusWhenConnected = () => {
      if (cancelled || !inputEl) return;
      if (inputEl.isConnected) inputEl.focus({ preventScroll: true });
      else requestAnimationFrame(focusWhenConnected);
    };
    focusWhenConnected();
  });
  const input = (
    <input
      ref={(el) => (inputEl = el)}
      id={props.id}
      name={props.id}
      type={props.type ?? 'text'}
      placeholder={props.placeholder}
      value={props.value}
      required={props.required ?? true}
      autocomplete={props.autocomplete ?? props.id}
      aria-label={props['aria-label']}
      aria-describedby={props['aria-describedby']}
      onInput={(event) => props.onInput(event.currentTarget.value)}
      class={cn(
        'obf-input py-3 text-sm text-ink placeholder:text-ink-placeholder focus:outline-none',
        props.suffix
          ? 'min-w-0 flex-1 bg-transparent pl-4 pr-3'
          : 'w-full rounded-2xl border border-edge bg-input px-4 transition-colors focus:border-ink/40 user-invalid:border-failure'
      )}
    />
  );
  return (
    <Show when={props.suffix} fallback={input}>
      {(suffix) => (
        <div class="flex min-w-0 rounded-2xl border border-edge bg-input transition-colors focus-within:border-ink/40 has-[input:user-invalid]:border-failure">
          {input}
          <span
            aria-hidden="true"
            class="relative flex shrink-0 select-none items-center whitespace-nowrap pl-3.5 pr-4 font-['Inter'] text-[13px] font-normal leading-5 tracking-[-0.01em] text-ink-muted"
          >
            <span class="pointer-events-none absolute inset-y-2.5 left-0 w-px bg-linear-to-b from-transparent via-ink/15 to-transparent" />
            {suffix()}
          </span>
        </div>
      )}
    </Show>
  );
}

export function FormError(props: { id?: string; message?: string }) {
  return (
    <Show when={props.message}>
      <p id={props.id} role="alert" class="text-xs text-failure leading-snug">
        {props.message}
      </p>
    </Show>
  );
}

/** Onboarding's pill buttons: filled for the main action, outlined otherwise. */
export function AuthButton(
  props: JSX.ButtonHTMLAttributes<HTMLButtonElement> & {
    variant?: 'primary' | 'secondary';
  }
) {
  const [local, rest] = splitProps(props, ['variant', 'class', 'type']);
  return (
    <button
      type={local.type ?? 'button'}
      class={cn(
        'flex min-h-14 w-full items-center justify-center gap-3 rounded-full px-6 py-3.5 text-base font-medium transition-[opacity,background-color] focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-ink disabled:opacity-40',
        local.variant === 'secondary'
          ? 'border border-edge text-ink hover:bg-ink/5'
          : 'bg-ink text-surface hover:opacity-90',
        local.class
      )}
      {...rest}
    />
  );
}
