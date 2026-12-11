import ArrowLeft from '@icon/system/regular/arrow-left.svg';
import ArrowRight from '@icon/system/regular/arrow-right.svg';
import { Show } from 'solid-js';
import { entryCopy } from './entry-copy';
import { AuthButton, FormError, FormInput } from './form-fields';

export function EmailForm(props: {
  email: string;
  password: string;
  passwordRequired: boolean;
  sending: boolean;
  error?: string;
  onEmailInput: (value: string) => void;
  onPasswordInput: (value: string) => void;
  onSubmit: () => void;
  onBack?: () => void;
}) {
  const copy = () => entryCopy();
  return (
    <form
      class="flex flex-col gap-3"
      onSubmit={(event) => {
        event.preventDefault();
        props.onSubmit();
      }}
    >
      <FormInput
        id="email"
        type="email"
        placeholder="name@company.com"
        value={props.email}
        onInput={props.onEmailInput}
      />
      <Show when={props.passwordRequired}>
        <FormInput
          id="password"
          type="password"
          placeholder={copy().passwordPlaceholder}
          value={props.password}
          onInput={props.onPasswordInput}
        />
      </Show>
      <FormError message={props.error} />
      <AuthButton
        type="submit"
        disabled={props.sending}
        aria-label={copy().continue}
        title={copy().continue}
      >
        <ArrowRight class="size-6 shrink-0" aria-hidden="true" />
      </AuthButton>
      <Show when={props.onBack}>
        <AuthButton
          variant="secondary"
          onClick={props.onBack}
          aria-label={copy().back}
          title={copy().back}
        >
          <ArrowLeft class="size-6 shrink-0" aria-hidden="true" />
        </AuthButton>
      </Show>
    </form>
  );
}
