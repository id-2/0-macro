import { MacroMarkIcon } from '@app/features/onboarding/components/macro-mark-icon';
import { OnboardingShell } from '@app/features/onboarding/components/onboarding-shell';
import { displayName, sourceUrl } from '@core/constant/brand';
import { type JSX, Show } from 'solid-js';

/** The centered sign-in card, framed and styled like onboarding's slides. */
export function LoginCard(props: {
  /** The header yields to the on-screen keyboard on phones. */
  compact: boolean;
  /** The agent signup page names what it creates. */
  agentSignup?: boolean;
  children: JSX.Element;
}) {
  return (
    <OnboardingShell>
      <div class="mx-auto flex w-full max-w-sm flex-col items-center text-center">
        <Show when={!props.compact}>
          <div
            aria-hidden="true"
            class="flex size-16 items-center justify-center rounded-[18px] text-ink"
            style={{
              background:
                'var(--onboarding-intro-background, linear-gradient(145deg, #171717, #090909 65%))',
              'box-shadow':
                'var(--onboarding-intro-shadow, inset .5px .5px 1px #ffffff1c, inset -.5px -.5px 1px #0008, 0 1px 1px #131313, 0 4px 10px #0005)',
            }}
          >
            <MacroMarkIcon class="size-10" />
          </div>
          <h1
            tabindex="-1"
            class="mt-8 font-[Roboto_Slab_Variable] text-[30px] font-[315] leading-[1.2] tracking-[-.025em] outline-none [text-wrap:balance] sm:text-[36px]"
          >
            {props.agentSignup
              ? 'Регистрация агента'
              : `Добро пожаловать в ${displayName}`}
          </h1>
          <p class="mt-4 font-[Inter_Variable] text-sm leading-6 text-ink-muted sm:text-[15px]">
            {props.agentSignup
              ? 'Используйте свой аккаунт Google или электронную почту. Далее вы получите токен SDK.'
              : 'Рабочее пространство с открытым исходным кодом'}
          </p>
        </Show>
        <div
          class={props.compact ? 'w-full text-left' : 'mt-9 w-full text-left'}
        >
          {props.children}
        </div>
        <p class="mt-8 text-xs leading-5 text-ink-extra-muted [text-wrap:balance]">
          Продолжая, вы соглашаетесь с{' '}
          <a
            href="/terms"
            class="underline underline-offset-2 hover:text-ink-muted"
          >
            условиями
          </a>{' '}
          и{' '}
          <a
            href="/privacy"
            class="underline underline-offset-2 hover:text-ink-muted"
          >
            политикой конфиденциальности
          </a>
          .
        </p>
        <p class="mt-3 text-xs leading-5 text-ink-extra-muted [text-wrap:balance]">
          {displayName} — модифицированная версия{' '}
          <a
            href="https://github.com/macro-inc/macro"
            target="_blank"
            rel="noreferrer"
            class="underline underline-offset-2 hover:text-ink-muted"
          >
            macro-inc/macro
          </a>{' '}
          от 12.11.2026, распространяемая в соответствии с действующими
          лицензионными уведомлениями.{' '}
          <a
            href={sourceUrl}
            target="_blank"
            rel="noreferrer"
            class="underline underline-offset-2 hover:text-ink-muted"
          >
            Исходный код
          </a>
          .
        </p>
      </div>
    </OnboardingShell>
  );
}
