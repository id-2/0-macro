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
  return (
    <input
      ref={(el) => (inputEl = el)}
      id={props.id}
      name={props.id}
      type={props.type ?? 'text'}
      placeholder={props.placeholder}
      value={props.value}
      required={props.required ?? true}
      autocomplete={props.autocomplete ?? props.id}
      onInput={(event) => props.onInput(event.currentTarget.value)}
      class="obf-input h-14 w-full rounded-2xl border border-edge bg-input px-4 py-3 font-['Inter',sans-serif] text-sm font-light not-italic text-ink placeholder:text-ink-placeholder transition-colors focus:border-ink/40 focus:outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ink user-invalid:border-failure"
    />
  );
}

export function FormError(props: { message?: string }) {
  return (
    <Show when={props.message}>
      <p
        role="alert"
        class="flex items-center justify-center gap-2 rounded-2xl border border-failure/20 bg-failure/[0.06] px-4 py-3 text-center font-['Inter',sans-serif] text-[13px] font-light not-italic leading-snug text-failure"
      >
        <svg
          width="15"
          height="15"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
          class="shrink-0"
        >
          <circle cx="12" cy="12" r="9" />
          <path d="M12 8v4" />
          <path d="M12 16h.01" />
        </svg>
        <span>{props.message}</span>
      </p>
    </Show>
  );
}

/** Onboarding's pill buttons: filled for the main action, outlined for secondary, borderless ghost for muted back arrows. */
export function AuthButton(
  props: JSX.ButtonHTMLAttributes<HTMLButtonElement> & {
    variant?: 'primary' | 'secondary' | 'ghost';
  }
) {
  const [local, rest] = splitProps(props, ['variant', 'class', 'type']);
  return (
    <button
      type={local.type ?? 'button'}
      class={cn(
        "flex h-14 min-h-14 w-full items-center justify-center gap-3 rounded-full px-6 py-3.5 font-['Inter',sans-serif] text-base font-light not-italic transition-[opacity,background-color,color] focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-ink disabled:opacity-40",
        local.variant === 'ghost'
          ? 'border-0 bg-transparent text-ink/45 shadow-none hover:bg-transparent hover:text-ink/70'
          : local.variant === 'secondary'
            ? 'border border-edge bg-transparent text-ink hover:bg-ink/5'
            : 'bg-ink text-surface hover:opacity-90',
        local.class
      )}
      {...rest}
    />
  );
}
