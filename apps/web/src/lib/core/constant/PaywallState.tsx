import { t } from '@app/lib/i18n';
import { createSignal } from 'solid-js';

const DAILY_LIMIT = 5;

export enum PaywallKey {
  PROJECT_LIMIT = 'PROJECT_LIMIT',
  FILE_LIMIT = 'FILE_LIMIT',
  IMAGE_LIMIT = 'IMAGE_LIMIT',
  CHAT_LIMIT = 'CHAT_LIMIT',
  O1_LIMIT = 'O1_LIMIT',
  CANVAS_CLIKED = 'CANVAS_CLIKED',
  SAVED_PROMPT = 'SAVED_PROMPT',
  REMOVE_SIGNATURE = 'REMOVE_SIGNATURE',
  MULTI_INBOX = 'MULTI_INBOX',
  TEAMS = 'TEAMS',
  ROUTINE_LIMIT = 'ROUTINE_LIMIT',
}

export type PaywallMessageMetadata = {
  description: string;
  learnMoreUrl?: string;
};

/** Why the paywall opened, in the interface language. */
export const PaywallMessages: Record<PaywallKey, PaywallMessageMetadata> = {
  [PaywallKey.PROJECT_LIMIT]: {
    get description() {
      return t('settingsPaywall.projectLimit');
    },
    learnMoreUrl: 'https://docs.rox.one/product/drive',
  },
  [PaywallKey.FILE_LIMIT]: {
    get description() {
      return t('settingsPaywall.fileLimit');
    },
  },
  [PaywallKey.CHAT_LIMIT]: {
    get description() {
      return t('settingsPaywall.chatLimit');
    },
    learnMoreUrl: 'https://docs.rox.one/product/agents',
  },
  [PaywallKey.IMAGE_LIMIT]: {
    get description() {
      return t('settingsPaywall.imageLimit', { count: DAILY_LIMIT });
    },
    learnMoreUrl: 'https://docs.rox.one/product/agents',
  },
  [PaywallKey.O1_LIMIT]: {
    get description() {
      return t('settingsPaywall.smartModels');
    },
    learnMoreUrl: 'https://docs.rox.one/product/agents',
  },
  [PaywallKey.CANVAS_CLIKED]: {
    get description() {
      return t('settingsPaywall.canvas');
    },
    learnMoreUrl: 'https://docs.rox.one/product/canvas',
  },
  [PaywallKey.SAVED_PROMPT]: {
    get description() {
      return t('settingsPaywall.savedPrompt');
    },
    learnMoreUrl: 'https://docs.rox.one/product/snippets',
  },
  [PaywallKey.REMOVE_SIGNATURE]: {
    get description() {
      return t('settingsPaywall.removeSignature');
    },
    learnMoreUrl: 'https://docs.rox.one/product/email',
  },
  [PaywallKey.MULTI_INBOX]: {
    get description() {
      return t('settingsPaywall.multiInbox');
    },
    learnMoreUrl: 'https://docs.rox.one/product/home',
  },
  [PaywallKey.TEAMS]: {
    get description() {
      return t('settingsPaywall.teams');
    },
    learnMoreUrl: 'https://docs.rox.one/account/teams',
  },
  [PaywallKey.ROUTINE_LIMIT]: {
    get description() {
      return t('settingsPaywall.routineLimit');
    },
  },
};

const [paywallOpen, setPaywallOpen] = createSignal(false);
// export const [paywallOpen, setPaywallOpen] = createControlledOpenSignal(false);
const [limitReached, _setLimitReached] = createSignal(false);
const [paywallKey, setPaywallKey] = createSignal<PaywallKey | null>(null);

export const usePaywallState = () => {
  const showPaywall = (errorKey?: PaywallKey | null) => {
    if (errorKey) {
      setPaywallKey(errorKey);
    }
    setPaywallOpen(true);
  };

  const hidePaywall = () => {
    setPaywallOpen(false);
    setPaywallKey(null);
  };
  return { paywallOpen, showPaywall, hidePaywall, limitReached, paywallKey };
};
