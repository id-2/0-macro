import ArrowLeft from '@icon/system/regular/arrow-left.svg';
import ArrowRight from '@icon/system/regular/arrow-right.svg';
import { Show } from 'solid-js';
import { AuthButton, FormError } from './form-fields';
import { OtpInput } from './otp-input';

export function VerifyForm(props: {
  email: string;
  code: string;
  verifying: boolean;
  canVerify: boolean;
  resendIn: number;
  resending: boolean;
  error?: string;
  onCodeInput: (value: string) => void;
  onVerify: (code?: string) => void;
  onResend: () => void;
  onBack: () => void;
}) {
  return (
    <form
      class="flex flex-col gap-6"
      onSubmit={(event) => {
        event.preventDefault();
        props.onVerify();
      }}
    >
      <div class="flex flex-col items-center text-center font-['Inter',sans-serif] not-italic">
        <p class="text-[13px] font-light leading-relaxed text-ink-muted">
          Enter the 6-digit code sent to
        </p>
        <div class="mt-2 inline-flex max-w-full items-center justify-center rounded-full border border-edge/80 bg-surface/75 px-3.5 py-1 shadow-[0_1px_2px_rgba(35,43,53,0.04)]">
          <p
            translate="no"
            title={props.email}
            class="truncate text-[13.5px] font-normal tracking-[-0.01em] text-ink"
          >
            {props.email}
          </p>
        </div>
      </div>

      <div class="flex flex-col gap-3">
        <OtpInput
          value={props.code}
          disabled={props.verifying}
          error={Boolean(props.error)}
          verifying={props.verifying}
          onInput={props.onCodeInput}
          onComplete={(code) => props.onVerify(code)}
        />
        <FormError message={props.error} />
      </div>

      <div class="flex flex-col gap-3">
        <AuthButton
          type="submit"
          disabled={!props.canVerify}
          aria-label="Verify"
        >
          <span>{props.verifying ? 'Verifying…' : 'Verify'}</span>
          <ArrowRight class="size-5 shrink-0" />
        </AuthButton>
        <div class="flex flex-col items-center gap-1.5 pt-1">
          <p
            class="text-center font-['Inter',sans-serif] text-[12.5px] font-light not-italic text-ink-muted"
            aria-live="polite"
          >
            Didn’t get the code? Check Spam or{' '}
            <button
              type="button"
              onClick={() => props.onResend()}
              disabled={
                props.resending || props.verifying || props.resendIn > 0
              }
              class="font-normal text-ink underline decoration-ink/30 underline-offset-4 transition-colors hover:decoration-ink disabled:no-underline disabled:text-ink-extra-muted"
            >
              <Show when={props.resendIn > 0} fallback="Resend">
                Resend ({props.resendIn}s)
              </Show>
            </button>
          </p>
          <AuthButton
            variant="ghost"
            onClick={props.onBack}
            aria-label="Change email"
            class="h-10 min-h-10 text-[13px]"
          >
            <ArrowLeft class="size-4 shrink-0" />
            <span>Change email</span>
          </AuthButton>
        </div>
      </div>
    </form>
  );
}
