import { interfaceLanguage, t } from '@app/lib/i18n';
import IconGoogleCalendar from '@icon/import/google-calendar.svg';
import IconGoogleDrive from '@icon/import/google-drive.svg';
import IconJira from '@icon/import/jira.svg';
import IconNotion from '@icon/import/notion.svg';
import IconGithub from '@icon/mcp-github.svg';
import IconLinear from '@icon/mcp-linear.svg';
import IconOutlook from '@icon/outlook-color.svg';
import IconSlack from '@icon/slack-color.svg';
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
  logos: [
    logo('Slack', IconSlack),
    logo('Notion', IconNotion),
    logo('Linear', IconLinear),
    logo('GitHub', IconGithub),
    logo('Google Drive', IconGoogleDrive),
    logo('Jira', IconJira),
  ],
  get headline() {
    return tr('Сделайте Rox центром работы', 'Make Rox your home base');
  },
  get pitch() {
    return tr(
      'Подключите привычные инструменты и пригласите коллег в Rox.',
      'Connect the tools you use every day and invite teammates to work in Rox.'
    );
  },
  get action() {
    return tr('Подключить инструменты', 'Connect tools');
  },
  get secondaryAction() {
    return tr('Пригласить команду', 'Invite team');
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
