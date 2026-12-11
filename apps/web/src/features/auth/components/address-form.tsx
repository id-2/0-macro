import { isAllowedHandle, mailboxAddress } from '@core/constant/mailbox-handle';
import ArrowLeft from '@icon/system/regular/arrow-left.svg';
import ArrowRight from '@icon/system/regular/arrow-right.svg';
import { createSignal, Show } from 'solid-js';
import { fireOnboardingConfetti } from '../motion/confetti';
import { animateConfirmWave, animateInputShake } from '../motion/kinetic-entry';
import { pushOnboardingToast } from '../motion/onboarding-toast-stack';
import { AuthButton, FormError } from './form-fields';

/** The local part the person chose, shown as their @rox.one address + rox.one profile. */
export function AddressForm(props: {
  local: string;
  sending: boolean;
  error?: string;
  onLocalInput: (value: string) => void;
  onSubmit: () => void;
  onBack: () => void;
}) {
  const [confirmed, setConfirmed] = createSignal(false);
  let inputWrapRef: HTMLDivElement | undefined;
  let submitBtnRef: HTMLButtonElement | undefined;
  let waveRef: HTMLSpanElement | undefined;
  let checkSvgRef: SVGSVGElement | undefined;

  const cleanLocal = () => props.local.trim().toLowerCase();
  const preview = () => {
    const local = cleanLocal();
    return local ? mailboxAddress(local) : '';
  };

  const handleSubmit = (event: SubmitEvent) => {
    event.preventDefault();
    const local = cleanLocal();
    if (!local || !isAllowedHandle(local)) {
      animateInputShake(inputWrapRef);
      props.onSubmit();
      return;
    }
    setConfirmed(true);
    animateConfirmWave(waveRef, checkSvgRef);
    fireOnboardingConfetti(submitBtnRef);
    pushOnboardingToast(
      `Выбран юзернейм @${local}`,
      `Адрес ${mailboxAddress(local)} и профиль rox.one/@${local}`
    );
    props.onSubmit();
  };

  return (
    <form class="flex flex-col gap-3" onSubmit={handleSubmit}>
      <h2 class="font-['Inter',sans-serif] text-base font-light not-italic text-ink">
        Выберите имя пользователя
      </h2>
      <p class="font-['Inter',sans-serif] text-sm font-light not-italic leading-snug text-ink-muted">
        Имя перед <strong class="font-normal text-ink">@rox.one</strong>. Ваш
        профиль будет доступен по адресу{' '}
        <strong class="font-normal text-ink">
          rox.one/@{cleanLocal() || 'username'}
        </strong>
        .
      </p>
      <div
        ref={inputWrapRef}
        class="flex h-14 w-full items-center rounded-2xl border border-edge bg-input p-1 pl-4 transition-colors focus-within:border-ink/40"
      >
        <input
          id="rox-handle"
          name="rox-handle"
          type="text"
          placeholder="Ваше имя"
          autocomplete="off"
          required
          value={props.local}
          onInput={(event) => {
            setConfirmed(false);
            props.onLocalInput(event.currentTarget.value);
          }}
          class="obf-input min-w-0 flex-1 bg-transparent font-['Inter',sans-serif] text-sm font-light not-italic text-ink placeholder:text-ink-placeholder focus:outline-none"
        />
        <span
          translate="no"
          class="flex h-11 shrink-0 items-center rounded-xl border border-ink/8 bg-[#e8eef6] px-3.5 font-['Inter',sans-serif] text-[13px] font-normal text-ink-muted"
        >
          @rox.one
        </span>
      </div>
      <Show when={preview()}>
        <p class="font-['Inter',sans-serif] text-xs font-light not-italic text-ink-muted">
          Ваш адрес: <span class="font-normal text-ink">{preview()}</span>
        </p>
      </Show>
      <FormError message={props.error} />
      <AuthButton
        ref={submitBtnRef}
        type="submit"
        disabled={props.sending}
        aria-label="Использовать этот адрес"
        title="Использовать этот адрес"
        class="relative overflow-hidden"
      >
        <span
          ref={waveRef}
          aria-hidden="true"
          class="pointer-events-none absolute inset-0 origin-left scale-x-0 bg-gradient-to-r from-emerald-600 via-emerald-500 to-emerald-400"
        />
        <Show
          when={confirmed()}
          fallback={
            <ArrowRight
              class="relative z-10 size-6 shrink-0"
              aria-hidden="true"
            />
          }
        >
          <svg
            ref={checkSvgRef}
            class="relative z-10 size-6 shrink-0"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2.1"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="M5 12.5 10 17.5 19 7.5" />
          </svg>
        </Show>
      </AuthButton>
      <AuthButton
        variant="ghost"
        onClick={props.onBack}
        aria-label="Назад"
        title="Назад"
      >
        <ArrowLeft class="size-6 shrink-0" aria-hidden="true" />
      </AuthButton>
    </form>
  );
}
