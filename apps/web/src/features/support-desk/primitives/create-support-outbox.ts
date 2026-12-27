import { buildPostMessageRequest } from '@channel/Input/message-payload';
import type { InputSnapshot } from '@channel/Input/types';
import { useUserId } from '@core/context/user';
import { invalidateSupport, sendSupportReply } from '@queries/support/support';
import { Telemetry } from '@rox-one/observability';
import type { PostMessage } from '@service-storage/messages';
import { useQueryClient } from '@tanstack/solid-query';
import { createSignal } from 'solid-js';
import { v7 as uuidv7 } from 'uuid';

export type OutgoingReply = {
  message: PostMessage & { id: string };
  status: 'sending' | 'failed' | 'sent';
};

/**
 * Replies on their way to a support channel. A reply keeps its id when it is
 * sent again, so one whose answer was lost isn't posted twice.
 */
export function createSupportOutbox(channelId: string) {
  const userId = useUserId();
  const queryClient = useQueryClient();
  const [replies, setReplies] = createSignal<OutgoingReply[]>([]);

  const setStatus = (id: string, status: OutgoingReply['status']) =>
    setReplies((current) =>
      current.map((reply) =>
        reply.message.id === id ? { ...reply, status } : reply
      )
    );

  const deliver = (message: OutgoingReply['message']) =>
    Telemetry.span('support.send_reply', async (span) => {
      span.setAttr('channel.id', channelId);
      span.setAttr('message.id', message.id);
      setStatus(message.id, 'sending');
      const sent = await sendSupportReply(channelId, message);
      span.setAttr('support.outcome', sent.isErr() ? 'failed' : 'sent');
      setStatus(message.id, sent.isErr() ? 'failed' : 'sent');
      // After a failure too: the reply may have arrived without its answer.
      await invalidateSupport(queryClient, userId() ?? '', channelId);
    });

  return {
    replies,
    send(snapshot: InputSnapshot, threadId?: string) {
      const message = {
        ...buildPostMessageRequest({ snapshot, threadId }),
        id: uuidv7(),
      };
      setReplies((current) => [...current, { message, status: 'sending' }]);
      return deliver(message);
    },
    retry: (reply: OutgoingReply) => deliver(reply.message),
    discard: (id: string) =>
      setReplies((current) =>
        current.filter(({ message }) => message.id !== id)
      ),
  };
}
