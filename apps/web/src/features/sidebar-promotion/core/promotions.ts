import { interfaceLanguage, t } from '@app/lib/i18n';
import IconOpenAI from '@core/component/AI/assets/openai.svg';
import IconClaude from '@icon/claude-color.svg';
import IconGoogleCalendar from '@icon/import/google-calendar.svg';
import IconGithub from '@icon/mcp-github.svg';
import IconOutlook from '@icon/outlook-color.svg';
import type { PromotionLogo } from '../components/logo-stack';

type PromotionCopy = {
  /** Dismissal key; changing it shows the card again to everyone. */
  id: string;
  logos: readonly PromotionLogo[];
  headline: string;
  /** Fills one line and most of a second at the default sidebar width. */
  pitch: string;
  action: string;
  secondaryAction?: string;
};

const logo = (name: string, icon: unknown): PromotionLogo => ({
  name,
  icon: icon as PromotionLogo['icon'],
});

const tr = (ru: string, en: string) => (interfaceLanguage() === 'en' ? en : ru);

export const HOME_SETUP_PROMOTION = {
  id: 'home-setup',
  logos: [logo('Claude', IconClaude), logo('ChatGPT', IconOpenAI)],
  get headline() {
    return tr('Настройте Rox с вашим ИИ', 'Set up Rox with your AI');
  },
  get pitch() {
    return tr(
      'Перенесите привычки и чаты, подключите рабочие сервисы.',
      'Bring your preferences and chats, and connect the services you use.'
    );
  },
  get action() {
    return tr('Начать настройку', 'Start setup');
  },
} satisfies PromotionCopy;

const CALENDAR_ACCOUNTS_ID = 'calendar-accounts';

/** The calendar card while an account it names needs attention. */
type AccountCaseCopy = {
  /** Dismissal key for this case. */
  id: string;
  headline: string;
  pitch: (emailAddress: string) => string;
  action: string;
  dismissLabel: string;
};

export const CALENDAR_ACCOUNTS_PROMOTION = {
  id: CALENDAR_ACCOUNTS_ID,
  logos: [logo('Google Calendar', IconGoogleCalendar)],
  /** Joins the logos while the server offers this user Outlook connections. */
  outlookLogo: logo('Outlook', IconOutlook),
  get headline() {
    return t('calendar.promotionHeadline');
  },
  get pitch() {
    return t('calendar.promotionPitch');
  },
  get action() {
    return t('calendar.promotionAction');
  },
  get dismissLabel() {
    return t('calendar.promotionDismiss');
  },
  /**
   * Shown instead while one of your accounts needs attention, in the words of
   * the calendar view's prompt and the app-wide toast.
   */
  accountCases: {
    /** Calendar access never granted, declined, or turned off. */
    enable: {
      id: CALENDAR_ACCOUNTS_ID,
      get headline() {
        return t('calendarPrompt.enableTitle');
      },
      pitch: (emailAddress: string) =>
        t('calendar.promotionEnablePitch', { email: emailAddress }),
      get action() {
        return t('calendar.promotionEnableAction');
      },
      get dismissLabel() {
        return t('calendar.promotionEnableDismiss');
      },
    },
    /**
     * A calendar that used to sync and lost its access. A new ask, like the
     * toast's: an older dismissal of this card must not hide it.
     */
    stopped: {
      id: `${CALENDAR_ACCOUNTS_ID}:stopped`,
      get headline() {
        return t('calendarPrompt.stoppedTitle');
      },
      pitch: (emailAddress: string) =>
        t('calendarPrompt.stoppedContent', { email: emailAddress }),
      get action() {
        return t('calendar.promotionReconnect');
      },
      get dismissLabel() {
        return t('calendar.promotionStoppedDismiss');
      },
    },
    /** A calendar grant that has expired. */
    reconnect: {
      id: CALENDAR_ACCOUNTS_ID,
      get headline() {
        return t('calendar.promotionReconnect');
      },
      pitch: (emailAddress: string) =>
        t('calendar.promotionReconnectPitch', { email: emailAddress }),
      get action() {
        return t('calendar.promotionReconnect');
      },
      get dismissLabel() {
        return t('calendar.promotionReconnectDismiss');
      },
    },
  },
} satisfies PromotionCopy & {
  outlookLogo: PromotionLogo;
  dismissLabel: string;
  accountCases: Record<'enable' | 'stopped' | 'reconnect', AccountCaseCopy>;
};

export const PULL_REQUEST_REPOSITORIES_PROMOTION = {
  id: 'pull-request-repositories',
  logos: [logo('GitHub', IconGithub)],
  get headline() {
    return tr('Добавьте больше репозиториев', 'Bring in more repositories');
  },
  get pitch() {
    return tr(
      'Подключите организации и репозитории GitHub, чтобы проверять их pull request прямо здесь.',
      'Add more GitHub orgs and repositories to review their pull requests right here.'
    );
  },
  get action() {
    return tr('Добавить репозитории', 'Add repositories');
  },
  /** Shown instead while no GitHub account is linked. */
  get connectAction() {
    return tr('Подключить GitHub', 'Connect GitHub');
  },
  /** Shown instead while the GitHub link has expired. */
  get reconnectAction() {
    return tr('Переподключить GitHub', 'Reconnect GitHub');
  },
} satisfies PromotionCopy & { connectAction: string; reconnectAction: string };
