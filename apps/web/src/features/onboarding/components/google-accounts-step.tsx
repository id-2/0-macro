import MicrosoftIcon from '@icon/microsoft-color.svg';
import GoogleIcon from '@icon/rox-google.svg';
import CheckIcon from '@icon/system/regular/check.svg';
import EnvelopeIcon from '@icon/system/regular/envelope.svg';
import HandIcon from '@icon/system/regular/hand-palm.svg';
import LockIcon from '@icon/system/regular/lock-key.svg';
import ShieldIcon from '@icon/system/regular/shield-check.svg';
import { Spinner } from '@ui/components/Spinner';
import { type JSX, Match, onCleanup, onMount, Show, Switch } from 'solid-js';
import { ContinueButton } from './controls';
import { animateOnboardingStep } from './motion/step-transition';

/** The outlined button every provider choice below Google's uses. */
function SecondaryProviderButton(props: {
  disabled: boolean;
  onClick: () => void;
  children: JSX.Element;
}) {
  return (
    <button
      type="button"
      disabled={props.disabled}
      onClick={() => props.onClick()}
      class="flex min-h-14 w-full items-center justify-center gap-3 rounded-full border border-edge bg-surface px-6 py-4 text-base font-medium text-ink transition-colors not-touch:hover:bg-hover dark-mode:border-transparent dark-mode:bg-composer dark-mode:glass-input focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-ink disabled:opacity-40"
    >
      {props.children}
    </button>
  );
}

export interface GoogleAccountsStepProps {
  mode?: 'work' | 'personal';
  /** Labels the external provider as an optional import after signup. */
  importMode?: boolean;
  accountEmail?: string;
  workConnected?: boolean;
  workNeedsReconnect?: boolean;
  personalEmail?: string;
  connecting?: 'work' | 'personal';
  /** The pending connection is Google's; distinguishes from the generic chooser. */
  googleConnecting?: boolean;
  /** The pending connection is the Microsoft one, not Google's. */
  microsoftConnecting?: boolean;
  /** The pending connection is the IMAP form, not Google's. */
  imapConnecting?: boolean;
  loading?: boolean;
  disabled?: boolean;
  error?: string;
  onRetry?: () => void;
  onConnectWork: () => void;
  onConnectPersonal: () => void;
  /** Sign-up offers Microsoft beside Google; the signed-in flow does not. */
  onConnectMicrosoft?: () => void;
  imapAddress?: string;
  onConnectImap?: () => void;
  onChooseAccount?: () => void;
  onContinue?: () => void;
  onSkip?: () => void;
}

/** One decision per screen, with the reason for access explained before consent. */
export function GoogleAccountsStep(props: GoogleAccountsStepProps) {
  let root!: HTMLDivElement;
  onMount(() => {
    const animation = animateOnboardingStep(root, 'in');
    onCleanup(() => animation?.cancel());
  });
  const personal = () => props.mode === 'personal';
  const connected = () =>
    personal() ? !!props.personalEmail : !!props.workConnected;
  const blocked = () =>
    !!props.disabled || !!props.loading || !!props.connecting;
  const withImap = () => !personal() && !!props.imapAddress && !connected();
  const withMicrosoft = () => !personal() && !!props.onConnectMicrosoft;
  const googleConnecting = () =>
    props.googleConnecting ??
    (!!props.connecting && !props.microsoftConnecting && !props.imapConnecting);
  const googleLabel = () => {
    if (props.loading) return 'Проверяем подключение…';
    if (googleConnecting()) return 'Открываем Google…';
    if (props.importMode)
      return personal()
        ? 'Импортировать личную почту'
        : 'Импортировать рабочую почту';
    if (withMicrosoft() || withImap()) return 'Продолжить с Google';
    if (personal()) return 'Подключить личную почту';
    if (props.workNeedsReconnect) return 'Переподключить рабочую почту';
    return 'Подключить рабочую почту';
  };
  return (
    <div
      ref={root}
      class="mx-auto flex w-full max-w-lg flex-col items-center py-2 text-center sm:py-4"
    >
      <header class="flex w-full flex-col items-center">
        <h1
          tabindex="-1"
          class="font-[Roboto_Slab_Variable] text-[clamp(22px,6.6vw,30px)] font-[315] leading-[1.2] tracking-[-.025em] [text-wrap:balance] sm:text-[36px]"
        >
          {withImap() ? (
            'Подключите рабочую почту.'
          ) : withMicrosoft() ? (
            <>
              Продолжите с рабочей <br />
              почтой и календарём.
            </>
          ) : (
            <>
              {personal() ? 'Добавьте личную' : 'Подключите рабочую'} <br />
              почту и календарь Google.
            </>
          )}
        </h1>
        <p class="mt-7 max-w-[440px] font-[Inter_Variable] text-sm font-normal leading-6 text-ink-muted max-[359px]:text-[13px] sm:text-[15px] [text-wrap:balance]">
          <Switch
            fallback={
              props.importMode
                ? 'Необязательно: импортируйте внешний ящик, чтобы читать, отправлять и упорядочивать письма и управлять его календарями. Ваш адрес Rox и встроенный Drive остаются при вас. Пароль хранится в Google, а подключение можно отключить в любой момент.'
                : 'Подключите Google, чтобы читать, отправлять и упорядочивать почту и управлять календарями в Rox. Агенты спрашивают разрешение перед отправкой письма. Пароль хранится в Google, а подключение можно отключить в любой момент.'
            }
          >
            <Match when={withImap()}>
<<<<<<< HEAD
              Читайте письма и отвечайте на них в Rox через почтовый ящик вашего
              адреса входа.
||||||| 969dd62ca1
              Read and reply to messages in Macro using the inbox for your
              sign-in address.
=======
              Read and reply to messages in Macro by connecting your sign-in
              address over IMAP. You can disconnect anytime.
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
            </Match>
            <Match when={withMicrosoft()}>
              {/* Fixed breaks: line 2 is 60–80% of line 1, and line 1 is no
                  wider than the heading's last line. Phones only fit the
                  short version. */}
              <span class="sm:hidden">
                Синхронизируйте почту и календарь.
                <br /> Отключить можно в любой момент.
              </span>
              <span class="hidden sm:inline">
                Безопасно синхронизируйте почту и календарь.
                <br /> Подключение можно отключить в любой момент.
              </span>
            </Match>
            <Match when={personal()}>
              Добавьте личный аккаунт для почты и календаря в Rox. Это
              необязательно: вход в Rox не изменится. Агенты спрашивают
              разрешение перед отправкой письма, а подключение можно отключить в
              любой момент.
            </Match>
          </Switch>
        </p>
      </header>

      <Show when={props.error}>
        <p role="alert" class="mt-5 max-w-md text-sm leading-6 text-ink-muted">
          {props.error}{' '}
          <Show when={props.onRetry}>
            <button
              type="button"
              onClick={props.onRetry}
              class="rounded-sm text-ink underline underline-offset-4"
            >
              Попробовать снова
            </button>
          </Show>
        </p>
      </Show>

      <div class="mt-7 flex w-full max-w-xs flex-col items-center gap-3">
        <Show
          when={connected()}
          fallback={
            <Show
              when={withImap() && props.onConnectImap}
              fallback={
                <button
                  type="button"
                  disabled={blocked()}
                  onClick={() =>
                    personal()
                      ? props.onConnectPersonal()
                      : props.onConnectWork()
                  }
                  class="ph-no-capture flex min-h-14 w-full items-center justify-center gap-3 rounded-full border border-transparent bg-ink px-6 py-4 text-base font-medium text-surface transition-opacity hover:opacity-90 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-ink disabled:opacity-40"
                >
                  <Show
                    when={googleConnecting() || props.loading}
                    fallback={
                      <GoogleIcon
                        viewBox="0 0 24 24"
                        class="size-5 shrink-0"
                        fill="currentColor"
                        stroke="none"
                        aria-hidden="true"
                      />
                    }
                  >
                    <Spinner decorative />
                  </Show>
                  {googleLabel()}
                </button>
              }
            >
              <button
                type="button"
                disabled={blocked()}
                onClick={() => props.onConnectImap?.()}
                class="ph-no-capture flex min-h-14 w-full items-center justify-center gap-3 rounded-full border border-transparent bg-ink px-6 py-4 text-base font-medium text-surface transition-opacity hover:opacity-90 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-ink disabled:opacity-40"
              >
                <Show
                  when={props.imapConnecting || props.loading}
                  fallback={
                    <EnvelopeIcon class="size-5 shrink-0" aria-hidden="true" />
                  }
                >
                  <Spinner decorative />
                </Show>
                <span class="min-w-0 truncate">
                  Connect {props.imapAddress}
                </span>
              </button>
              <SecondaryProviderButton
                disabled={blocked()}
                onClick={() => props.onConnectWork()}
              >
                <Show
                  when={googleConnecting()}
                  fallback={
                    <GoogleIcon
                      viewBox="0 0 24 24"
                      class="size-5 shrink-0"
                      fill="currentColor"
                      stroke="none"
                      aria-hidden="true"
                    />
                  }
                >
                  <Spinner decorative />
                </Show>
                {googleLabel()}
              </SecondaryProviderButton>
            </Show>
          }
        >
          <p
            role="status"
            class="flex max-w-full items-center gap-2 text-sm leading-6 text-ink-muted [overflow-wrap:anywhere]"
          >
            <CheckIcon class="size-4 shrink-0 text-ink" />
            {personal() ? props.personalEmail : 'Рабочая почта подключена'}
          </p>
          <Show when={props.onContinue}>
            <ContinueButton
              label={personal() ? 'Выбрать интеграции' : 'Продолжить'}
              disabled={blocked()}
              onClick={() => props.onContinue?.()}
            />
          </Show>
        </Show>
        <Show when={!connected() && withMicrosoft()}>
          <SecondaryProviderButton
            disabled={blocked()}
            onClick={() => props.onConnectMicrosoft?.()}
          >
            <Show
              when={props.microsoftConnecting}
              fallback={
                <MicrosoftIcon
                  class="size-[18px] shrink-0"
                  aria-hidden="true"
                />
              }
            >
              <Spinner decorative />
            </Show>
            {props.microsoftConnecting
              ? 'Открываем Microsoft…'
              : props.importMode
                ? 'Импортировать из Microsoft'
                : 'Продолжить с Microsoft'}
          </SecondaryProviderButton>
        </Show>
<<<<<<< HEAD
        <Show when={withImap() && props.onConnectImap}>
          <SecondaryProviderButton
            disabled={blocked()}
            onClick={() => props.onConnectImap?.()}
          >
            <EnvelopeIcon class="size-5 shrink-0" aria-hidden="true" />
            <span class="ph-no-capture min-w-0 truncate">
              Подключить {props.imapAddress}
            </span>
          </SecondaryProviderButton>
        </Show>
||||||| 969dd62ca1
        <Show when={withImap() && props.onConnectImap}>
          <SecondaryProviderButton
            disabled={blocked()}
            onClick={() => props.onConnectImap?.()}
          >
            <EnvelopeIcon class="size-5 shrink-0" aria-hidden="true" />
            <span class="ph-no-capture min-w-0 truncate">
              Connect {props.imapAddress}
            </span>
          </SecondaryProviderButton>
        </Show>
=======
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
        <Show when={withImap() && props.onChooseAccount}>
          <SecondaryProviderButton
            disabled={blocked()}
            onClick={() => props.onChooseAccount?.()}
          >
            Использовать другой аккаунт
          </SecondaryProviderButton>
        </Show>
        <Show when={!connected() && props.onSkip}>
          <button
            type="button"
            disabled={!!props.connecting}
            onClick={props.onSkip}
            class="rounded-lg px-4 py-2 text-sm text-ink-muted hover:text-ink focus-visible:outline-2 focus-visible:outline-ink disabled:opacity-40"
          >
            Пропустить пока
          </button>
        </Show>
      </div>

      <Show when={!personal() && props.accountEmail}>
        <p class="ph-no-capture mt-3 max-w-sm text-xs leading-5 text-ink-extra-muted [overflow-wrap:anywhere]">
          {props.accountEmail}
        </p>
      </Show>

      <section
        aria-label="Гарантии конфиденциальности"
        class="mt-9 grid w-full grid-cols-1 gap-6 border-t border-edge-muted pt-6 min-[360px]:grid-cols-3 min-[360px]:gap-3 sm:gap-6"
      >
        <div data-privacy-item class="flex min-w-0 flex-col items-center">
          <LockIcon class="size-5 text-ink-muted" aria-hidden="true" />
          <h2 class="mt-3 text-xs font-medium leading-5 text-ink">
            Без хранения данных
          </h2>
          <p class="mt-1 text-[11px] leading-[1.6] text-ink-extra-muted sm:text-xs">
            Соглашения с
            <br />
            OpenAI и Anthropic
          </p>
        </div>
        <div data-privacy-item class="flex min-w-0 flex-col items-center">
          <ShieldIcon class="size-5 text-ink-muted" aria-hidden="true" />
          <h2 class="mt-3 text-xs font-medium leading-5 text-ink">
            Проверенная безопасность
          </h2>
          <p class="mt-1 text-[11px] leading-[1.6] text-ink-extra-muted sm:text-xs">
            SOC 2 · ISO 27001
            <br />
            CASA Tier 2
          </p>
        </div>
        <div data-privacy-item class="flex min-w-0 flex-col items-center">
          <HandIcon class="size-5 text-ink-muted" aria-hidden="true" />
          <h2 class="mt-3 text-xs font-medium leading-5 text-ink">
            Данные не продаём
          </h2>
          <p class="mt-1 text-[11px] leading-[1.6] text-ink-extra-muted sm:text-xs">
            Без обучения
            <br />
            общих моделей ИИ.
          </p>
        </div>
      </section>
    </div>
  );
}
