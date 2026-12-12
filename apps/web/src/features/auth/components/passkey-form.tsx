import ArrowLeft from '@icon/system/regular/arrow-left.svg';
import ArrowRight from '@icon/system/regular/arrow-right.svg';
import { createEffect, on, Show } from 'solid-js';
import { animateInputShake } from '../motion/kinetic-entry';
import { AuthButton, FormError } from './form-fields';

/** A new account adds a passkey. A known account uses the one it already has. */
export function PasskeyForm(props: {
  mode: 'enroll' | 'assert';
  busy: boolean;
  error?: string;
  onSubmit: () => void;
  onBack: () => void;
}) {
  const enroll = () => props.mode === 'enroll';
  let formRef: HTMLFormElement | undefined;

  createEffect(
    on(
      () => Boolean(props.error),
      (hasError, hadError) => {
        if (hasError && !hadError) animateInputShake(formRef);
      },
      { defer: true }
    )
  );

  const actionLabel = () => (enroll() ? 'Add passkey' : 'Use passkey');

  return (
    <form
      ref={formRef}
      class="flex flex-col gap-3.5"
      onSubmit={(event) => {
        event.preventDefault();
        props.onSubmit();
      }}
    >
      <div class="rounded-2xl border border-edge/80 bg-white/75 px-5 py-6 text-center shadow-[0_8px_24px_-16px_rgba(35,43,53,0.18)] backdrop-blur-sm">
        <div
          aria-hidden="true"
          class={
            props.busy
              ? 'mx-auto mb-3.5 flex size-12 items-center justify-center rounded-2xl border border-emerald-500/35 bg-[#e8eef6] text-ink ring-4 ring-emerald-500/15 transition-all animate-pulse'
              : 'mx-auto mb-3.5 flex size-12 items-center justify-center rounded-2xl border border-ink/10 bg-[#e8eef6] text-ink transition-all'
          }
        >
          <svg
            width="22"
            height="22"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.6"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="M12 11a2 2 0 0 1 2 2c0 1.4-.4 3.2-1.1 4.5" />
            <path d="M9.5 14.5c.3-1.8 1.2-3.5 2.5-3.5" />
            <path d="M7.1 17.6A9.8 9.8 0 0 1 6.5 13a5.5 5.5 0 0 1 11 0c0 1.8-.3 3.4-.9 4.8" />
            <path d="M4.3 15.6A8.8 8.8 0 0 1 4 13a8 8 0 0 1 16 0c0 .7-.1 1.4-.2 2.1" />
            <path d="M12 19.5c-.2.5-.5 1-.8 1.4" />
          </svg>
        </div>
        <h2 class="font-['Inter',sans-serif] text-[17px] font-normal not-italic tracking-[-0.015em] text-ink">
          {actionLabel()}
        </h2>
        <p class="mt-1.5 font-['Inter',sans-serif] text-[13px] font-light not-italic leading-relaxed text-ink-muted">
          <Show
            when={enroll()}
            fallback="Confirm with your saved passkey on this device to finish signing in."
          >
            Use Touch ID, Face ID, or your device PIN for instant sign-in. This
            passkey stays on this device and confirms it’s you.
          </Show>
        </p>
        <div class="mt-4 flex flex-wrap items-center justify-center gap-1.5">
          <span class="rounded-full border border-edge bg-surface/70 px-2.5 py-0.5 font-['Inter',sans-serif] text-[11px] font-normal text-ink-muted">
            Stays on device
          </span>
          <span class="rounded-full border border-edge bg-surface/70 px-2.5 py-0.5 font-['Inter',sans-serif] text-[11px] font-normal text-ink-muted">
            No password needed
          </span>
        </div>
      </div>

      <FormError message={props.error} />

      <AuthButton
        type="submit"
        disabled={props.busy}
        aria-label={actionLabel()}
      >
        <span>
          {props.busy
            ? enroll()
              ? 'Waiting for device…'
              : 'Verifying…'
            : actionLabel()}
        </span>
        <ArrowRight class="size-5 shrink-0" aria-hidden="true" />
      </AuthButton>

      <AuthButton
        variant="ghost"
        onClick={props.onBack}
        aria-label="Back"
        class="text-sm"
      >
        <ArrowLeft class="size-4 shrink-0" aria-hidden="true" />
        <span>Back</span>
      </AuthButton>
    </form>
  );
}
