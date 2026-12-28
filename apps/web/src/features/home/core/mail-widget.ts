import type { EmailEntity } from '@entity/types/entity';

/** One letter as the mail widget lists it. */
export type MailRow = {
  id: string;
  subject: string;
  sender: string;
  unread: boolean;
  time?: number;
  /** The day it is due, `YYYY-MM-DD`. */
  dueOn?: string;
  /** It is in an inbox the person owns, so a reply can be drafted in it. */
  own: boolean;
};

export type MailBrief = {
  /** Letters whose sender waits for the person. */
  needsReply: number;
  /** Letters the person sent that nobody has answered. */
  awaiting: number;
  /** Letters due today or earlier. */
  due: number;
};

type Inbox = { needs_reauth: boolean };

/** Whether there is mail to read, before any of it is. */
export type MailConnection =
  | 'loading'
  | 'error'
  | 'no_access'
  | 'not_connected'
  | 'expired'
  | 'connected';

/** What the list of inboxes says. One that still works is enough. */
export function mailConnection(
  inboxes: readonly Inbox[]
): Extract<MailConnection, 'not_connected' | 'expired' | 'connected'> {
  if (inboxes.length === 0) return 'not_connected';
  return inboxes.every((inbox) => inbox.needs_reauth) ? 'expired' : 'connected';
}

/** A list can still hold a letter marked done a moment ago. */
const isOpen = (letter: EmailEntity) => !letter.done;

export const isIncoming = (letter: EmailEntity): boolean =>
  isOpen(letter) && !letter.isDraft && letter.hasReceivedMail !== false;

/** The Focus letters that wait for the person's reply, in Focus's order. */
export const lettersToAnswer = (focus: readonly EmailEntity[]): EmailEntity[] =>
  focus.filter((letter) => isOpen(letter) && letter.focus?.needsReply);

export function mailBrief(
  focus: readonly EmailEntity[],
  today: string
): MailBrief {
  const open = focus.filter(isOpen);
  return {
    needsReply: lettersToAnswer(open).length,
    awaiting: open.filter(
      (letter) => letter.focus?.needsFollowUp && !letter.focus.needsReply
    ).length,
    due: open.filter(
      (letter) => letter.focus?.dueOn && letter.focus.dueOn <= today
    ).length,
  };
}

export function mailRow(
  letter: EmailEntity,
  ownInboxes: readonly string[]
): MailRow {
  return {
    id: letter.id,
    subject: letter.name,
    sender: letter.senderName || letter.senderEmail || '',
    unread: !letter.isRead,
    time: letter.updatedAt ? new Date(letter.updatedAt).getTime() : undefined,
    dueOn: letter.focus?.dueOn ?? undefined,
    own: letter.linkId !== undefined && ownInboxes.includes(letter.linkId),
  };
}
