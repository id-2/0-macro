import type { dssFetch } from './client';
import type {
  Message,
  MessageCursor,
  MessageListPage,
  MessageThread,
  PostMessage,
} from './messages';

/** What the support desk is for the signed-in person. */
export type SupportViewer = {
  isOperator: boolean;
  supportUserId?: string | null;
  /** The support channel of the person's workspace, or their own. */
  channelId?: string | null;
};

/** One support channel, as an operator sees it. */
export type SupportChannel = {
  channelId: string;
  /** Absent for a person who belongs to no workspace. */
  teamId?: string | null;
  /** The workspace's name, or the person's. */
  teamName: string;
  teamHandle: string;
  memberCount: number;
  unreadCount: number;
  lastMessage?: {
    senderId: string;
    content: string;
    createdAt: string;
  } | null;
};

export type SupportParticipant = {
  userId: string;
  isSupport: boolean;
  /** Absent when the server can't tell who is connected. */
  online?: boolean | null;
  lastOnlineAt?: string | null;
};

const TIMELINE_PAGE = 40;

/** The support desk: operators act in a support channel as the support user. */
export function createSupportClient(fetch: typeof dssFetch) {
  const channel = (id: string) => `/support/channels/${encodeURIComponent(id)}`;
  return {
    viewer: () => fetch<SupportViewer>('/support/me'),
    channels: () => fetch<SupportChannel[]>('/support/channels'),
    participants: (channelId: string) =>
      fetch<SupportParticipant[]>(`${channel(channelId)}/participants`),
    timeline: (channelId: string, cursor?: MessageCursor) => {
      const selection = JSON.stringify({ cursor, limit: TIMELINE_PAGE });
      return fetch<MessageListPage>(
        `${channel(channelId)}/messages?${new URLSearchParams({ selection })}`
      );
    },
    thread: (channelId: string, rootId: string) =>
      fetch<MessageThread>(
        `${channel(channelId)}/threads/${encodeURIComponent(rootId)}`
      ),
    /** Posting the same `id` again returns the message already stored. */
    reply: (channelId: string, message: PostMessage & { id: string }) =>
      fetch<Message>(`${channel(channelId)}/messages`, {
        method: 'POST',
        body: JSON.stringify(message),
      }),
    markRead: (channelId: string) =>
      fetch(`${channel(channelId)}/read`, { method: 'POST' }),
  };
}
