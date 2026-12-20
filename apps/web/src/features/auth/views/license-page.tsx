import { OnboardingShell } from '@app/features/onboarding/components/onboarding-shell';
import { interfaceLanguage } from '@app/lib/i18n';
import { RoxMark } from '@core/component/RoxMark';
import { displayName, sourceUrl } from '@core/constant/brand';
import { A } from '@solidjs/router';
import { Show } from 'solid-js';

/**
 * Public legal & open-source license notice relocated outside the sign-in screen (R-08).
 * Accessible at `/app/license` without authentication.
 */
export function LicenseView() {
  const isEnglish = () => interfaceLanguage() === 'en';
  return (
    <OnboardingShell forceLapis>
      <article class="mx-auto flex w-full max-w-md flex-col items-center gap-6 text-center">
        <div
          aria-hidden="true"
          class="size-16 overflow-hidden rounded-[18px] bg-surface shadow-[0_8px_24px_-12px_rgba(35,43,53,0.22)]"
        >
          <RoxMark cover class="size-full" />
        </div>
        <h1 class="font-['Inter',sans-serif] text-[26px] font-light not-italic leading-[1.2] tracking-[-0.02em] text-ink">
          <Show when={isEnglish()} fallback="Лицензия и правовая информация">
            License &amp; Legal Notice
          </Show>
        </h1>
        <div class="flex flex-col gap-4 text-left font-['Inter',sans-serif] text-sm font-light not-italic leading-6 text-ink-muted">
          <Show
            when={isEnglish()}
            fallback={
              <>
                <p>
                  {displayName} — модифицированная версия{' '}
                  <a
                    href="https://github.com/macro-inc/macro"
                    target="_blank"
                    rel="noreferrer"
                    class="text-ink underline underline-offset-2 hover:text-ink-muted"
                  >
                    macro-inc/macro
                  </a>{' '}
                  от 12.11.2026, распространяемая в соответствии с действующими
                  лицензионными уведомлениями.{' '}
                  <a
                    href={sourceUrl}
                    target="_blank"
                    rel="noreferrer"
                    class="text-ink underline underline-offset-2 hover:text-ink-muted"
                  >
                    Исходный код
                  </a>
                  .
                </p>
                <p>
                  Используя {displayName}, вы соглашаетесь с{' '}
                  <a
                    href="/terms"
                    class="text-ink underline underline-offset-2 hover:text-ink-muted"
                  >
                    условиями использования
                  </a>{' '}
                  и{' '}
                  <a
                    href="/privacy"
                    class="text-ink underline underline-offset-2 hover:text-ink-muted"
                  >
                    политикой конфиденциальности
                  </a>
                  .
                </p>
              </>
            }
          >
            <p>
              {displayName} is a modified version of{' '}
              <a
                href="https://github.com/macro-inc/macro"
                target="_blank"
                rel="noreferrer"
                class="text-ink underline underline-offset-2 hover:text-ink-muted"
              >
                macro-inc/macro
              </a>{' '}
              (modified 2026-11-12) distributed under the applicable license
              notices.{' '}
              <a
                href={sourceUrl}
                target="_blank"
                rel="noreferrer"
                class="text-ink underline underline-offset-2 hover:text-ink-muted"
              >
                Source code
              </a>
              .
            </p>
            <p>
              By using {displayName}, you agree to our{' '}
              <a
                href="/terms"
                class="text-ink underline underline-offset-2 hover:text-ink-muted"
              >
                terms
              </a>{' '}
              and{' '}
              <a
                href="/privacy"
                class="text-ink underline underline-offset-2 hover:text-ink-muted"
              >
                privacy policy
              </a>
              .
            </p>
          </Show>
        </div>
        <A
          href="/welcome"
          class="font-['Inter',sans-serif] text-sm font-light text-ink underline underline-offset-4 hover:text-ink-muted"
        >
          <Show when={isEnglish()} fallback="Вернуться ко входу">
            Back to sign in
          </Show>
        </A>
      </article>
    </OnboardingShell>
  );
}
