import ArrowLeft from '@icon/system/regular/arrow-left.svg';
import { Show } from 'solid-js';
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
  return (
    <form
      class="flex flex-col gap-3"
      onSubmit={(event) => {
        event.preventDefault();
        props.onSubmit();
      }}
    >
      <h2 class="font-['Inter',sans-serif] text-base font-light not-italic text-ink">
        {enroll() ? 'Добавить ключ доступа' : 'Использовать ключ доступа'}
      </h2>
      <Show when={enroll()}>
        <p class="font-['Inter',sans-serif] text-sm font-light not-italic leading-snug text-ink-muted">
          Этот ключ остаётся на этом устройстве и подтверждает, что это вы.
        </p>
      </Show>
      <FormError message={props.error} />
      <AuthButton type="submit" disabled={props.busy}>
        {enroll() ? 'Добавить ключ доступа' : 'Использовать ключ доступа'}
      </AuthButton>
      <AuthButton variant="secondary" onClick={props.onBack}>
        <ArrowLeft class="size-5 shrink-0" />
        Назад
      </AuthButton>
    </form>
  );
}
