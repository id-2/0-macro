import { t } from '@app/lib/i18n';
import BirdIcon from '@phosphor/bird.svg';
import BriefcaseIcon from '@phosphor/briefcase.svg';
import ChatCircleDotsIcon from '@phosphor/chat-circle-dots.svg';
import ChatsTeardropIcon from '@phosphor/chats-teardrop.svg';
import TelegramLogo from '@phosphor/telegram-logo.svg';
import WhatsappLogo from '@phosphor/whatsapp-logo.svg';
import BirdIconBold from '@phosphor-icons/core/bold/bird-bold.svg';
import BriefcaseIconBold from '@phosphor-icons/core/bold/briefcase-bold.svg';
import ChatCircleDotsIconBold from '@phosphor-icons/core/bold/chat-circle-dots-bold.svg';
import ChatsTeardropIconBold from '@phosphor-icons/core/bold/chats-teardrop-bold.svg';
import TelegramLogoBold from '@phosphor-icons/core/bold/telegram-logo-bold.svg';
import WhatsappLogoBold from '@phosphor-icons/core/bold/whatsapp-logo-bold.svg';
import type { ExternalChatProvider } from '@service-storage/generated/schemas/externalChatProvider';
import type { Component, JSX } from 'solid-js';

type Icon = Component<JSX.SvgSVGAttributes<SVGSVGElement>>;

/** How a provider is named and drawn, apart from its formatting code. */
export type ProviderIdentity = {
  /** The service's name in copy: "Connect WhatsApp". */
  label: string;
  icon: Icon;
  boldIcon: Icon;
};

/**
 * Names and logos alone, for surfaces outside the conversation (entity icons,
 * notifications) that shouldn't load the registry's formatting code. A
 * service the icon set has no logo for gets a plain glyph, not a drawn copy.
 */
const IDENTITIES: Record<ExternalChatProvider, ProviderIdentity> = {
  whatsapp: {
    label: 'WhatsApp',
    icon: WhatsappLogo,
    boldIcon: WhatsappLogoBold,
  },
  telegram: {
    label: 'Telegram',
    icon: TelegramLogo,
    boldIcon: TelegramLogoBold,
  },
  max: {
    label: 'MAX',
    icon: ChatCircleDotsIcon,
    boldIcon: ChatCircleDotsIconBold,
  },
  vk_teams: {
    label: 'VK Teams',
    icon: ChatsTeardropIcon,
    boldIcon: ChatsTeardropIconBold,
  },
  bitrix24: {
    // Its own name differs by language.
    get label() {
      return t('messengerBots.bitrixName');
    },
    icon: BriefcaseIcon,
    boldIcon: BriefcaseIconBold,
  },
  lark: { label: 'Lark', icon: BirdIcon, boldIcon: BirdIconBold },
};

export function providerIdentity(
  provider: ExternalChatProvider
): ProviderIdentity {
  return IDENTITIES[provider];
}
