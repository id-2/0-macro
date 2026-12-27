import ArrowUpIcon from '@icon/system/regular/arrow-up.svg';
import CaretDownIcon from '@icon/system/regular/caret-down.svg';
import { For, type JSX, Show } from 'solid-js';

function EvidenceLink(props: { href: string; children: JSX.Element }) {
  return (
    <a
      href={props.href}
      target="_blank"
      rel="noreferrer"
      class="rounded-sm text-ink-muted underline decoration-ink-extra-muted underline-offset-4 hover:text-ink focus-visible:outline-1 focus-visible:outline-offset-4 focus-visible:outline-ink"
    >
      {props.children}
    </a>
  );
}

type TrustQuestion = { title: string; answer: () => JSX.Element };

const GOOGLE_QUESTIONS: TrustQuestion[] = [
  {
    title: 'Зачем Google запрашивает эти разрешения?',
    answer: () => (
      <>
        Доступ к Gmail позволяет Rox читать, отправлять и упорядочивать письма,
        а также перемещать их в корзину. Контакты помогают подбирать
        получателей; настройки почты поддерживают подпись и фильтры. При
        подключении Календаря его разрешения позволяют Rox показывать календари
        и создавать или изменять события. Google показывает точный список
        разрешений до вашего согласия.
      </>
    ),
  },
  {
    title: 'Получает ли Rox мой пароль Google?',
    answer: () => (
      <>
        Нет. Вы входите и подтверждаете доступ в Google. Google выдаёт Rox
        авторизацию на одобренные разрешения; пароль Google остаётся в Google.
      </>
    ),
  },
  {
    title: 'Используется ли моя почта для обучения ИИ?',
    answer: () => (
      <>
        Данные, полученные через API Google Workspace, не используются для
        разработки или обучения общих моделей ИИ. Кроме того, Rox соблюдает
        соглашения о нулевом хранении данных с OpenAI и Anthropic при обработке
        моделями.
      </>
    ),
  },
  {
    title: 'Как отозвать доступ?',
    answer: () => (
      <>
        Подключение можно отключить в настройках Rox или отозвать доступ в
        аккаунте Google. Отзыв доступа и удаление уже сохранённых в Rox данных —
        разные действия. Запросить удаление аккаунта и данных можно, как описано
        в нашей{' '}
        <EvidenceLink href="https://rox.one/privacy/">
          Политике конфиденциальности
        </EvidenceLink>
        .
      </>
    ),
  },
];

/** Microsoft sign-in is identity-only; Outlook access is its own consent. */
const MICROSOFT_QUESTIONS: TrustQuestion[] = [
  {
    title: 'Что вход через Microsoft передаёт Rox?',
    answer: () => (
      <>
        Только вашу личность: имя, адрес электронной почты и идентификатор
        аккаунта Microsoft. Microsoft может описывать это как вход, просмотр
        базового профиля и сохранение доступа. Сам по себе вход не даёт Rox
        доступ к вашей почте или календарю.
      </>
    ),
  },
  {
    title: 'Почему Outlook запрашивает больше разрешений?',
    answer: () => (
      <>
        После входа Rox отдельно запрашивает у Microsoft доступ к Outlook.
        Доступ к почте позволяет Rox читать, отправлять и упорядочивать
        сообщения; контакты помогают подбирать получателей; настройки ящика
        поддерживают правила и часовой пояс; доступ к календарю позволяет Rox
        показывать календари и создавать или изменять события. Microsoft
        показывает точный список разрешений до вашего согласия, а этот шаг можно
        пропустить и подключиться позже в настройках.
      </>
    ),
  },
  {
    title:
      'Что делать, если организации нужен администратор для одобрения Rox?',
    answer: () => (
      <>
        В некоторых рабочих и учебных аккаунтах только администратор может
        одобрять приложения. Если из-за этого вход через Microsoft недоступен,
        продолжите с электронной почтой. Если это блокирует подключение Outlook,
        пропустите его: аккаунт Rox продолжит работать, а подключиться можно
        после одобрения администратора.
      </>
    ),
  },
];

<<<<<<< HEAD
/** Optional reading, grounded in Rox's privacy policy and Google/Microsoft permissions. */
||||||| 969dd62ca1
const SECURITY_QUESTIONS: TrustQuestion[] = [
  {
    title: 'What does zero data retention mean?',
    answer: () => (
      <>
        When you use an agent, information needed for your request is processed
        by its model provider. Our agreements with OpenAI and Anthropic provide
        zero data retention and no training on that data. This concerns model
        processing: Macro still stores the workspace content needed to provide
        the service.
      </>
    ),
  },
  {
    title: 'Who can access production data?',
    answer: () => (
      <>
        Production access is restricted to authorized engineering staff, and
        development runs in a separate environment. Personnel who process
        customer data are bound by confidentiality obligations.
      </>
    ),
  },
  {
    title: 'Can my team review the security evidence?',
    answer: () => (
      <>
        Yes. Our security program includes SOC 2, ISO 27001, and Google CASA
        Tier 2, with external audits and penetration testing. Visit our{' '}
        <EvidenceLink href="https://security.rox.one">
          Trust Center
        </EvidenceLink>{' '}
        for security information. Our{' '}
        <EvidenceLink href="https://rox.one/dpa">
          Data Processing Agreement
        </EvidenceLink>{' '}
        describes confidentiality, safeguards, subprocessors, and data return or
        deletion.
      </>
    ),
  },
  {
    title: 'Is Macro open source?',
    answer: () => (
      <>
        Macro is open source: you can inspect our{' '}
        <EvidenceLink href="https://github.com/macro-inc/macro">
          code on GitHub
        </EvidenceLink>
        .
      </>
    ),
  },
];

/** Optional reading, grounded in Macro's privacy policy, DPA, and security material. */
=======
/** IMAP connects mail only using a password or app-specific password. */
const IMAP_QUESTIONS: TrustQuestion[] = [
  {
    title: 'What does connecting over IMAP access?',
    answer: () => (
      <>
        IMAP connects your email only — Macro uses it to read, send, and
        organize messages in your mailbox, without calendar access. Agents ask
        for your approval before sending email.
      </>
    ),
  },
  {
    title: 'How is my IMAP password stored?',
    answer: () => (
      <>
        When your mail provider supports app-specific passwords, use one instead
        of your main password. Macro encrypts IMAP and SMTP credentials at rest
        with dedicated keys and removes them immediately if you disconnect in
        Settings.
      </>
    ),
  },
];

const SECURITY_QUESTIONS: TrustQuestion[] = [
  {
    title: 'What does zero data retention mean?',
    answer: () => (
      <>
        When you use an agent, information needed for your request is processed
        by its model provider. Our agreements with OpenAI and Anthropic provide
        zero data retention and no training on that data. This concerns model
        processing: Macro still stores the workspace content needed to provide
        the service.
      </>
    ),
  },
  {
    title: 'Who can access production data?',
    answer: () => (
      <>
        Production access is restricted to authorized engineering staff, and
        development runs in a separate environment. Personnel who process
        customer data are bound by confidentiality obligations.
      </>
    ),
  },
  {
    title: 'Can my team review the security evidence?',
    answer: () => (
      <>
        Yes. Our security program includes SOC 2, ISO 27001, and Google CASA
        Tier 2, with external audits and penetration testing. Visit our{' '}
        <EvidenceLink href="https://security.rox.one">
          Trust Center
        </EvidenceLink>{' '}
        for security information. Our{' '}
        <EvidenceLink href="https://rox.one/dpa">
          Data Processing Agreement
        </EvidenceLink>{' '}
        describes confidentiality, safeguards, subprocessors, and data return or
        deletion.
      </>
    ),
  },
  {
    title: 'Is Macro open source?',
    answer: () => (
      <>
        Macro is open source: you can inspect our{' '}
        <EvidenceLink href="https://github.com/macro-inc/macro">
          code on GitHub
        </EvidenceLink>
        .
      </>
    ),
  },
];

/** Optional reading, grounded in Macro's privacy policy, DPA, and security material. */
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
export function OnboardingTrustDetails(props: {
  topic: 'google';
  /**
   * The step also offers Microsoft: adds what Microsoft sign-in asks for and
   * the Outlook consent that follows it.
   */
  microsoft?: boolean;
  /** The step advises connecting the verified sign-in address over IMAP. */
  imap?: boolean;
  /** Fine print shown under the policy links, such as sign-up terms. */
  legal?: JSX.Element;
}) {
<<<<<<< HEAD
  const microsoft = () => props.microsoft === true;
  const questions = () =>
    microsoft()
      ? [...GOOGLE_QUESTIONS, ...MICROSOFT_QUESTIONS]
      : GOOGLE_QUESTIONS;
||||||| 969dd62ca1
  const google = () => props.topic === 'google';
  const microsoft = () => google() && props.microsoft === true;
  const questions = () => {
    if (!google()) return SECURITY_QUESTIONS;
    return microsoft()
      ? [...GOOGLE_QUESTIONS, ...MICROSOFT_QUESTIONS]
      : GOOGLE_QUESTIONS;
  };
=======
  const google = () => props.topic === 'google';
  const microsoft = () => google() && props.microsoft === true;
  const imap = () => google() && props.imap === true;
  const questions = () => {
    if (!google()) return SECURITY_QUESTIONS;
    return [
      ...(imap() ? IMAP_QUESTIONS : []),
      ...GOOGLE_QUESTIONS,
      ...(microsoft() ? MICROSOFT_QUESTIONS : []),
    ];
  };
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b

  return (
    <section class="mx-auto w-full max-w-[608px] px-6 pb-20 pt-20 font-[Inter_Variable] text-sm leading-7 text-ink-muted sm:pb-28 sm:pt-24 sm:text-[15px]">
      <div class="mb-10 h-px w-12 bg-edge" aria-hidden="true" />
      <p class="mb-4 text-xs text-ink-extra-muted">
        {imap()}>Email account connection</Match>
          <Match when={microsoft()
          ? 'Подключение аккаунта Google или Microsoft'
          : 'Подключение аккаунта Google'}
      </p>
      <h2
        tabindex="-1"
        class="mb-7 text-2xl font-medium leading-8 tracking-tight text-ink outline-none sm:text-[28px] sm:leading-9"
      >
        Разрешения для почты и календаря
      </h2>
      <Show when={imap()}>
        <h3 class="mb-3 text-base font-medium text-ink">
          Connecting with IMAP
        </h3>
        <div class="mb-12 space-y-5">
          <p>
            IMAP connects your mailbox for reading, sending, and organizing
            email in Macro. It does not connect calendars, and you can skip it
            for now or disconnect anytime in Settings.
          </p>
          <p>
            Macro looks up your mail provider’s IMAP and SMTP server settings
            for you to confirm before connecting. Your password or app-specific
            password is encrypted at rest and deleted when you disconnect.
          </p>
        </div>
      </Show>
      <div class="space-y-5">
        <p>
          Rox запрашивает доступ к аккаунту Google, чтобы читать, отправлять и
          упорядочивать почту и управлять подключёнными календарями. Google
          перечисляет разрешения до того, как вы одобрите подключение.
        </p>
        <p>
          Почтовые агенты Rox показывают черновик и спрашивают разрешение перед
          отправкой.
        </p>
        <p>
          Вы входите через Google. Rox не получает ваш пароль Google. Вход в Rox
          остаётся прежним; личный аккаунт подключается по желанию. Подключение
          можно отключить в настройках Rox или отозвать доступ в аккаунте
          Google.
        </p>
      </div>
      <Show when={microsoft()}>
        <h3 class="mb-3 mt-12 text-base font-medium text-ink">
          Продолжение с Microsoft
        </h3>
        <div class="space-y-5">
          <p>
            Вход через Microsoft запрашивает только вашу личность: имя, адрес
            электронной почты и идентификатор аккаунта Microsoft. Он не даёт Rox
            доступ к вашей почте или календарю.
          </p>
          <p>
            Доступ к почте и календарю Outlook — отдельное согласие Microsoft
            после входа. Microsoft перечисляет разрешения до вашего одобрения;
            шаг можно пропустить и подключиться позже.
          </p>
          <p>
            Rox не получает ваш пароль Microsoft. Отключить Outlook можно в
            настройках Rox или убрать доступ Rox в аккаунте Microsoft.
          </p>
        </div>
      </Show>
      <h3 class="mb-3 mt-12 text-base font-medium text-ink">Частые вопросы</h3>
      <div class="border-t border-edge-muted">
        <For each={questions()}>
          {(question) => (
            <details class="group border-b border-edge-muted">
              <summary class="flex list-none items-start justify-between gap-5 rounded-sm py-5 text-sm font-medium leading-6 text-ink-muted hover:text-ink focus-visible:outline-1 focus-visible:outline-offset-4 focus-visible:outline-ink [&::-webkit-details-marker]:hidden">
                {question.title}
                <CaretDownIcon
                  class="mt-1 size-4 shrink-0 text-ink-extra-muted transition-transform group-open:rotate-180 motion-reduce:transition-none"
                  aria-hidden="true"
                />
              </summary>
              <p class="pb-6 pr-6 font-normal">{question.answer()}</p>
            </details>
          )}
        </For>
      </div>
      <p class="mt-8 text-xs leading-6 text-ink-extra-muted">
        Подробнее — в нашей{' '}
        <EvidenceLink href="https://rox.one/privacy/">
          Политике конфиденциальности
        </EvidenceLink>{' '}
        и{' '}
        <EvidenceLink href="https://security.rox.one">
          Центре доверия
        </EvidenceLink>
        .
      </p>
      <Show when={props.legal}>
        <p class="mt-3 text-xs leading-6 text-ink-extra-muted">{props.legal}</p>
      </Show>
      <button
        type="button"
        class="mt-10 inline-flex items-center gap-2 rounded-sm py-2 text-sm text-ink-muted hover:text-ink focus-visible:outline-1 focus-visible:outline-offset-4 focus-visible:outline-ink"
        onClick={(event) => {
          const scroller = event.currentTarget.closest(
            '[data-onboarding-scroll]'
          );
          scroller
            ?.querySelector<HTMLElement>('h1')
            ?.focus({ preventScroll: true });
          scroller?.scrollTo({
            top: 0,
            behavior: window.matchMedia('(prefers-reduced-motion: reduce)')
              .matches
              ? 'instant'
              : 'smooth',
          });
        }}
      >
        Вернуться к настройке <ArrowUpIcon class="size-4" aria-hidden="true" />
      </button>
    </section>
  );
}
