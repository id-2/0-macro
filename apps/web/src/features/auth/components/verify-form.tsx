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
      class="flex flex-col gap-3.5"
      onSubmit={(event) => {
        event.preventDefault();
        props.onVerify();
      }}
    >
      <div class="mb-0.5 text-center font-['Inter',sans-serif] not-italic">
        <p class="text-[13px] font-light leading-relaxed text-ink-muted">
          Enter the 6-digit code sent to
        </p>
        <p
          translate="no"
          title={props.email}
          class="mt-1 truncate text-[14px] font-normal tracking-[-0.01em] text-ink"
        >
          {props.email}
        </p>
      </div>
      <OtpInput
        value={props.code}
        disabled={props.verifying}
        error={Boolean(props.error)}
        verifying={props.verifying}
        onInput={props.onCodeInput}
        onComplete={(code) => props.onVerify(code)}
      />
      <p
        class="text-center font-['Inter',sans-serif] text-[12px] font-light not-italic text-ink-muted"
        aria-live="polite"
      >
        Didn’t get the code? Check Spam or{' '}
        <button
          type="button"
          onClick={() => props.onResend()}
          disabled={props.resending || props.verifying || props.resendIn > 0}
          class="font-normal text-ink underline decoration-ink/30 underline-offset-4 transition-colors hover:decoration-ink disabled:no-underline disabled:text-ink-extra-muted"
        >
          <Show when={props.resendIn > 0} fallback="Resend">
            Resend ({props.resendIn}s)
          </Show>
        </button>
      </p>
      <FormError message={props.error} />
      <AuthButton type="submit" disabled={!props.canVerify} aria-label="Verify">
        <span>{props.verifying ? 'Verifying…' : 'Verify'}</span>
        <ArrowRight class="size-5 shrink-0" />
      </AuthButton>
      <AuthButton
        variant="ghost"
        onClick={props.onBack}
        aria-label="Change email"
        class="text-sm"
      >
        <ArrowLeft class="size-4 shrink-0" />
        <span>Change email</span>
      </AuthButton>
    </form>
  );
}
