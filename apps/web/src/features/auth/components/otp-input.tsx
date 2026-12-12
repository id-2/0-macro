import { cn } from '@ui';
import {
  createEffect,
  createSignal,
  Index,
  on,
  onCleanup,
  onMount,
  Show,
} from 'solid-js';
import { EMAIL_CODE_LENGTH } from '../core/email-code';
import { animateInputShake } from '../motion/kinetic-entry';

/**
 * Segmented 6-digit one-time-code input inspired by 21st.dev `input-otp-10`:
 * six tactile slots backed by a single invisible numeric input stretched over
 * them so focus, paste, backspace, and `autocomplete="one-time-code"` behave
 * natively, paired with glowing slot feedback and a tracked monospace status
 * indicator beneath the slots.
 */
export function OtpInput(props: {
  length?: number;
  value: string;
  disabled?: boolean;
  error?: boolean;
  verifying?: boolean;
  onInput: (value: string) => void;
  onComplete?: (value: string) => void;
}) {
  const length = () => props.length ?? EMAIL_CODE_LENGTH;
  let inputEl: HTMLInputElement | undefined;
  let containerRef: HTMLDivElement | undefined;
  const [focused, setFocused] = createSignal(false);

  onMount(() => {
    // The Stepper's outin Transition mounts this JSX before attaching it to
    // the document, so poll until connected — cancelled on unmount, or a
    // node discarded before attaching would keep the rAF loop alive.
    let cancelled = false;
    onCleanup(() => {
      cancelled = true;
    });
    const focusWhenConnected = () => {
      if (cancelled || !inputEl) return;
      if (inputEl.isConnected) inputEl.focus({ preventScroll: true });
      else requestAnimationFrame(focusWhenConnected);
    };
    focusWhenConnected();
  });

  // Disabling the input while a code is checked drops its focus, and with it
  // the phone keyboard; take it back so a rejected code can be retyped.
  createEffect(
    on(
      () => props.disabled,
      (disabled, wasDisabled) => {
        if (wasDisabled && !disabled) inputEl?.focus({ preventScroll: true });
      },
      { defer: true }
    )
  );

  createEffect(
    on(
      () => Boolean(props.error),
      (hasError, hadError) => {
        if (hasError && !hadError) animateInputShake(containerRef);
      },
      { defer: true }
    )
  );

  const activeIndex = () => Math.min(props.value.length, length() - 1);

  const statusText = () => {
    if (props.verifying) return 'VERIFYING CODE…';
    if (props.value.length === 0) return `AWAITING ${length()}-DIGIT CODE…`;
    if (props.value.length < length())
      return `${props.value.length} OF ${length()} DIGITS`;
    return 'CODE COMPLETE';
  };

  // Strip non-digits before limiting the length so formatted pastes like
  // "919 513" keep every code digit.
  const handleInput = (el: HTMLInputElement) => {
    const value = el.value.replace(/\D/g, '').slice(0, length());
    if (el.value !== value) el.value = value;
    props.onInput(value);
    if (value.length === length()) props.onComplete?.(value);
  };

  return (
    <div ref={containerRef} class="flex flex-col items-center">
      <div class="relative w-full">
        <input
          ref={(el) => {
            inputEl = el;
          }}
          type="text"
          inputMode="numeric"
          pattern="[0-9]*"
          autocapitalize="off"
          autocorrect="off"
          spellcheck={false}
          autocomplete="one-time-code"
          data-1p-ignore
          data-lpignore="true"
          data-bwignore="true"
          data-form-type="other"
          value={props.value}
          disabled={props.disabled}
          onInput={(e) => handleInput(e.currentTarget)}
          onFocus={() => setFocused(true)}
          onBlur={() => setFocused(false)}
          aria-label="One-time code"
          class="absolute inset-0 z-10 size-full cursor-text opacity-0"
        />
        <div
          class="grid gap-2 sm:gap-2.5"
          style={{
            'grid-template-columns': `repeat(${length()}, minmax(0, 1fr))`,
          }}
        >
          <Index each={Array.from({ length: length() })}>
            {(_, index) => {
              const char = () => props.value[index] ?? '';
              const isActive = () =>
                focused() && !props.disabled && index === activeIndex();
              const isFilled = () => char().length > 0;
              return (
                <div
                  data-otp-slot={index}
                  data-active={String(isActive())}
                  data-filled={String(isFilled())}
                  class={cn(
                    'relative flex h-14 items-center justify-center rounded-2xl border bg-white/90 text-[22px] font-medium tabular-nums text-ink shadow-[0_1px_2px_rgba(35,43,53,0.06)] transition-all duration-200',
                    props.error
                      ? 'border-failure/60 ring-2 ring-failure/10'
                      : props.verifying
                        ? 'border-emerald-500/45 ring-2 ring-emerald-500/15'
                        : isActive()
                          ? 'scale-[1.03] border-ink/60 bg-white ring-4 ring-ink/10 shadow-[0_6px_20px_-8px_rgba(35,43,53,0.28)]'
                          : isFilled()
                            ? 'border-ink/25 bg-white'
                            : 'border-edge'
                  )}
                >
                  <Show when={isFilled()}>
                    <span class="animate-[otp-pop_180ms_cubic-bezier(0.22,1,0.36,1)]">
                      {char()}
                    </span>
                  </Show>
                  <Show when={isActive() && !isFilled()}>
                    <span
                      aria-hidden="true"
                      class="h-5 w-[1.5px] rounded-full bg-ink/70 animate-[otp-caret_1.05s_steps(1)_infinite]"
                    />
                  </Show>
                </div>
              );
            }}
          </Index>
        </div>
      </div>
      <p
        aria-live="polite"
        class={cn(
          'mt-2.5 text-center font-mono text-[10.5px] font-normal uppercase tracking-[0.16em]',
          props.verifying
            ? 'text-emerald-700'
            : props.error
              ? 'text-failure'
              : 'text-ink-extra-muted'
        )}
      >
        {statusText()}
      </p>
    </div>
  );
}
