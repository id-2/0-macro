import { t } from '@app/lib/i18n';
import type { ExternalChatProvider } from '@service-storage/generated/schemas/externalChatProvider';
import type { ExternalChatReplyBlock } from '@service-storage/generated/schemas/externalChatReplyBlock';
import { match, P } from 'ts-pattern';
import { chatProvider } from '../providers';
import type { InboundAttachment } from './attachments';
import {
  disappearingLabel,
  type Mention,
  type Person,
  type RichContent,
} from './rich';

/** Feature vocabulary; transport decoding lives in queries/. */
export type ChatSummary = {
  id: string;
  /** The service the chat lives in. */
  provider: ExternalChatProvider;
  /** A group, or a one-to-one chat (named after the other person). */
  kind: 'group' | 'direct';
  name: string;
  /** The Macro user who added it; only they share it on. */
  ownerId: string;
  unreadCount: number;
  /** False for viewers who can only read. */
  canSend: boolean;
  /** Why the viewer can't send, when they can't. */
  sendReason?: ExternalChatReplyBlock;
  /** Importing earlier messages from the owner's phone. */
  backfill?: ChatBackfill;
  /** The provider community the group belongs to. */
  community?: { id: string; name: string; announcements: boolean };
  /** The group's or person's picture as the owner's account sees it; initials when absent. */
  pictureUrl?: string;
};
/**
 * Importing the chat's earlier messages from the owner's phone after it was
 * added. Absent for groups added before imports existed.
 */
export type ChatBackfill = {
  /** `waiting_for_message`: nobody has posted since adding; nothing to import from yet. */
  state:
    | 'waiting_for_message'
    | 'pending'
    | 'running'
    | 'waiting_for_phone'
    | 'done'
    | 'partial';
  /** Messages the phone sent, including ones already shown. */
  imported: number;
};
export type ChatDetail = {
  id: string;
  provider: ExternalChatProvider;
  /** A group, or a one-to-one chat: `name` is the person, no roster. */
  kind: 'group' | 'direct';
  name: string;
  ownerId: string;
  accessLevel: 'view' | 'comment' | 'edit' | 'owner';
  canSend: boolean;
  sendReason?: ExternalChatReplyBlock;
  phone?: string;
  lastReadMessageId?: string;
  unreadCount: number;
  /** The group's or person's picture as the owner's account sees it. */
  pictureUrl?: string;
  /** `pictureUrl`: as the owner's account sees it; initials when absent. */
  members: { id: string; name: string; admin: boolean; pictureUrl?: string }[];
  /** The service doesn't tell who is in the group, so `members` is empty. */
  membersUnknown?: boolean;
  backfill?: ChatBackfill;
  /** The provider's timer while disappearing messages are on; Macro keeps all. */
  disappearingSeconds?: number;
  /** The provider community the group belongs to. */
  community?: { name: string; announcements: boolean };
  limits: {
    textBytes: number;
    /** Characters per text, for a service that counts them. */
    textChars?: number;
    /** Characters under a file; `0` when it takes none, else the text's limit. */
    captionChars?: number;
    attachmentBytes: number;
    attachmentTypes: string[];
    editSeconds: number;
    mutations: ('reaction' | 'edit' | 'delete')[];
  };
};
export type ChatMessage = {
  id: string;
  /** `system`: a group event (`rich.type === 'system'`), drawn as a line. */
  kind: 'message' | 'system';
  /** `pictureUrl`: their provider picture as the owner's account sees it. */
  sender: { name: string; userId?: string; pictureUrl?: string };
  body: string;
  /** People `@<token>` in the body stands for. */
  mentions: Mention[];
  /** WhatsApp marked it forwarded. */
  forwarded: boolean;
  /** A poll, location, contact card, event or system line. */
  rich?: RichContent;
  sentAt: string;
  edited: boolean;
  deleted: boolean;
  replyTo?: string;
  /** Reactors earliest first; `mine` when the viewer is one of them. */
  reactions: { emoji: string; reactors: Person[]; mine: boolean }[];
  attachments: InboundAttachment[];
  /** Sent from this page and not yet in WhatsApp; never openable. */
  pending?: boolean;
};
export type MessagePage = { messages: ChatMessage[]; before?: string };
export type ChatSend =
  /** `mentions`: participant ids; the text names each as `@<digits>`. */
  | { kind: 'text'; text: string; replyTo?: string; mentions?: string[] }
  | { kind: 'media'; uploadId: string; caption?: string; replyTo?: string }
  | { kind: 'reaction'; messageId: string; emoji: string }
  | { kind: 'edit'; messageId: string; text: string }
  | { kind: 'delete'; messageId: string };

/** A recorded send, as DSS reports its progress. */
export type SendProgress = {
  id: string;
  state: 'pending' | 'sending' | 'unknown' | 'accepted' | 'failed';
  messageId?: string;
  errorCode?: string;
};

/**
 * Why a write did not go through. `refused` was never recorded, so the same
 * draft can be sent again; `unknown` may have been recorded, so a retry reuses
 * its idempotency key.
 */
export type SendFailure =
  | { kind: 'refused'; reason: string }
  | { kind: 'unknown' };

/** Both identity and the current backend limit are required for message changes. */
export function canChangeMessage(
  message: ChatMessage,
  userId: string | undefined,
  group: ChatDetail,
  now: number,
  operation: 'edit' | 'delete'
): boolean {
  const age = now - Date.parse(message.sentAt);
  return (
    !!userId &&
    group.canSend &&
    !message.pending &&
    group.limits.mutations.includes(operation) &&
    !message.deleted &&
    message.sender.userId === userId &&
    age >= 0 &&
    age < group.limits.editSeconds * 1000
  );
}

export function composerNote(
  chat: ChatDetail,
  /** Who owns the chat, for "Only Ana can reply in this chat". */
  ownerName?: string
): string {
  const { label, sendsAs } = chatProvider(chat.provider);
  if (sendsAs === 'bot') return botComposerNote(chat, label, ownerName);
  if (chat.canSend)
    return chat.phone
      ? t('externalConversation.sendingAs', { phone: chat.phone })
      : t('externalConversation.sendingFrom', { provider: label });
  return match(chat.sendReason)
    .with(P.union('no_account', 'disconnected'), () =>
      t('externalConversation.connectToReply', { provider: label })
    )
    .with('not_added', () =>
      chat.kind === 'direct'
        ? ownerName
          ? t('externalConversation.onlyNamedReplies', { name: ownerName })
          : t('externalConversation.onlyOwnerReplies')
        : t('externalConversation.notInChat', { provider: label })
    )
    .with('not_allowed', () =>
      t('externalConversation.cannotPost', { provider: label })
    )
    .with('unavailable', () => t('externalConversation.noLongerSyncing'))
    .with(undefined, () =>
      t('externalConversation.sendingUnavailable', { provider: label })
    )
    .exhaustive();
}

/** The bot is its owner's alone, so for everyone else the chat is read-only. */
function botComposerNote(
  chat: ChatDetail,
  label: string,
  ownerName: string | undefined
): string {
  if (chat.canSend)
    return t('externalConversation.sendingFromBot', { provider: label });
  if (chat.accessLevel !== 'owner')
    return ownerName
      ? t('externalConversation.onlyNamedReplies', { name: ownerName })
      : t('externalConversation.onlyOwnerReplies');
  return match(chat.sendReason)
    .with(P.union('no_account', 'disconnected'), () =>
      t('externalConversation.connectBotToReply', { provider: label })
    )
    .with(P.union('not_added', 'not_allowed'), () =>
      t('externalConversation.botCannotPost', { provider: label })
    )
    .with('unavailable', () => t('externalConversation.noLongerSyncing'))
    .with(undefined, () =>
      t('externalConversation.sendingUnavailable', { provider: label })
    )
    .exhaustive();
}

/** "Message Test 11 as +1…": the composer says who is sending. */
export function composerPlaceholder(group: ChatDetail): string {
  if (chatProvider(group.provider).sendsAs === 'bot')
    return t('externalConversation.messageAsBot', { name: group.name });
  return group.phone
    ? t('externalConversation.messageAs', {
        name: group.name,
        phone: group.phone,
      })
    : t('externalConversation.messageTo', { name: group.name });
}

/** Whether `text` is longer than the service takes, in bytes or characters. */
export function tooLong(
  text: string,
  limits: Pick<ChatDetail['limits'], 'textBytes' | 'textChars'>
): boolean {
  return (
    new TextEncoder().encode(text).length > limits.textBytes ||
    // UTF-16 code units, as DSS counts them.
    (limits.textChars !== undefined && text.length > limits.textChars)
  );
}

/** Whether `text` can go under a file; otherwise it goes on its own. */
export function fitsCaption(
  text: string,
  limits: Pick<ChatDetail['limits'], 'captionChars'>
): boolean {
  return (
    limits.captionChars === undefined || text.length <= limits.captionChars
  );
}

/** A send's outcome after DSS recorded it. */
export function recordedOutcome(
  progress: SendProgress,
  /** The provider's name: "WhatsApp didn't accept this message." */
  label: string
): 'waiting' | 'accepted' | { failed: string } {
  return match(progress.state)
    .with(P.union('pending', 'sending'), () => 'waiting' as const)
    .with('accepted', () => 'accepted' as const)
    .with(P.union('failed', 'unknown'), () => ({
      failed: deliveryFailure(progress, label),
    }))
    .exhaustive();
}

/** Known delivery failures in plain words; never a provider response. */
function deliveryFailure(progress: SendProgress, label: string): string {
  // DSS never resends an unknown outcome. Sending the restored draft again is
  // the person's decision, and it can arrive twice.
  if (progress.state === 'unknown')
    return t('externalConversation.notConfirmed', { provider: label });
  return match(progress.errorCode ?? '')
    .with('send_expired', () =>
      t('externalConversation.sendExpired', { provider: label })
    )
    .with('chat_detached', () => t('externalConversation.stoppedBeforeSend'))
    .with('target_unavailable', () =>
      t('externalConversation.targetGone', { provider: label })
    )
    .with(P.union('disconnected', 'account_disconnected', 'reconnected'), () =>
      t('externalConversation.disconnectedBeforeSend', { provider: label })
    )
    .with('recipient_not_on_provider', () =>
      t('externalConversation.notOnProvider', { provider: label })
    )
    .with('rate_limited', () =>
      t('externalConversation.providerLimiting', { provider: label })
    )
    .with('token_refused', () =>
      t('externalConversation.botSignedOut', { provider: label })
    )
    .with('bot_not_allowed', () =>
      t('externalConversation.botNotAllowed', { provider: label })
    )
    .with('chat_not_found', () =>
      t('externalConversation.botNotInChat', { provider: label })
    )
    .with('file_too_large', () =>
      t('externalConversation.fileTooLarge', { provider: label })
    )
    .with(P.union('file_refused', 'file_unavailable', 'file_not_ready'), () =>
      t('externalConversation.fileRefused', { provider: label })
    )
    .with('file_reply_unsupported', () =>
      t('externalConversation.fileReplyUnsupported', { provider: label })
    )
    .with('caption_unsupported', () =>
      t('externalConversation.captionUnsupported', { provider: label })
    )
    .otherwise(() =>
      t('externalConversation.notAccepted', { provider: label })
    );
}

/** While history is still coming from the owner's phone; quiet once it settled. */
export function backfillStatus(
  backfill: ChatBackfill | undefined,
  /** The import runs on the owner's phone; others are told whose. */
  viewerOwns: boolean
): string | undefined {
  if (!backfill) return undefined;
  return (
    match(backfill.state)
      .with(P.union('pending', 'running'), () =>
        t('externalConversation.importing')
      )
      // The owner gets the import bar with its button instead.
      .with('waiting_for_phone', () =>
        viewerOwns ? undefined : t('externalConversation.waitsForPhone')
      )
      .with(P.union('waiting_for_message', 'done', 'partial'), () => undefined)
      .exhaustive()
  );
}

/** "Launch · Design", or "Launch · Announcements" for its announcement group. */
export function chatTitle(group: ChatDetail): string {
  if (!group.community) return group.name;
  return `${group.community.name} · ${group.community.announcements ? t('externalConversation.announcements') : group.name}`;
}

/** The provider deletes this chat's messages after a while; Macro doesn't. */
export function disappearingNote(chat: ChatDetail): string | undefined {
  if (!chat.disappearingSeconds) return undefined;
  const { label } = chatProvider(chat.provider);
  const timer = disappearingLabel(String(chat.disappearingSeconds));
  return timer
    ? t('externalConversation.disappearingTimed', { provider: label, timer })
    : t('externalConversation.disappearing', { provider: label });
}

/** Shown above the oldest message once the import stopped at its limit. */
export function historyStartNote(chat: ChatDetail): string | undefined {
  return chat.backfill?.state === 'partial'
    ? t('externalConversation.historyStays', {
        provider: chatProvider(chat.provider).label,
      })
    : undefined;
}
