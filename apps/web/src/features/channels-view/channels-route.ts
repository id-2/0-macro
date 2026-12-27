import { createSearchParamsCodec } from '@app/lib/split-router';
import { z } from 'zod';
import type { ChannelsTab } from './types';

export const channelsSearch = {
  namespace: 'channels',
  schema: z
    .object({
      tab: z.enum(['browse', 'recents', 'threads']),
      messageId: z.string(),
      threadId: z.string(),
      seek: z.string(),
      /** `contacts` opens Chat on its contact list; empty leaves the list as it is. */
      list: z.enum(['', 'contacts']),
    })
    // A thread-only URL targets the root in every conversation host.
    .transform((value) => ({
      ...value,
      messageId: value.messageId || value.threadId,
    })),
  defaults: {
    tab: 'browse' as ChannelsTab,
    messageId: '',
    threadId: '',
    seek: '',
    list: '' as '' | 'contacts',
  },
};

export const channelsSearchCodec = createSearchParamsCodec(channelsSearch);
