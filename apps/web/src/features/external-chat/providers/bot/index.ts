import type { ExternalChatProvider } from '@service-storage/generated/schemas/externalChatProvider';
import { providerIdentity } from '../identity';
import type { ChatProvider } from '../index';
import { markdownToPlain, plainToMarkdown } from './formatting';

/**
 * A messenger reached through the owner's bot. Its adapters send and receive
 * plain text, and a bot has no roster to mention people from.
 */
export function botProvider(
  provider: ExternalChatProvider,
  badgeClass: string
): ChatProvider {
  const identity = providerIdentity(provider);
  return {
    icon: identity.icon,
    boldIcon: identity.boldIcon,
    get label() {
      return identity.label;
    },
    badgeClass,
    sendsAs: 'bot',
    fileReplies: true,
    formatting: {
      toMarkdown: plainToMarkdown,
      fromMarkdown: markdownToPlain,
    },
    composerFeatures: {
      mentions: 'participants',
      createItems: false,
      gifs: false,
      richBlocks: false,
    },
  };
}
