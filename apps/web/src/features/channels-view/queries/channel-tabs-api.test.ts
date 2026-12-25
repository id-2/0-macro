import { CombinedError } from '@urql/core';
import { GraphQLError } from 'graphql';
import { describe, expect, it } from 'vitest';
import { ChannelTabRefusedError } from '../components/ChannelTabsBar';
import { createChannelTabsApiAdapter } from './channel-tabs-api';

function adapterFailingWith(error: CombinedError) {
  const answer = () => ({ toPromise: async () => ({ error }) });
  return createChannelTabsApiAdapter(() => ({
    mutation: answer,
    query: answer,
  }));
}

const refused = new CombinedError({
  graphQLErrors: [
    new GraphQLError('denied', { extensions: { code: 'FORBIDDEN' } }),
  ],
});
const offline = new CombinedError({ networkError: new Error('offline') });

const payload = {
  channelId: 'channel',
  kind: 'document',
  title: 'Spec',
  targetEntityId: 'document',
} as const;

describe('createChannelTabsApiAdapter', () => {
  it('reports a refused change so the bar can undo it', async () => {
    const adapter = adapterFailingWith(refused);
    await expect(adapter.createTab?.(payload)).rejects.toBeInstanceOf(
      ChannelTabRefusedError
    );
    await expect(adapter.deleteTab?.('channel', 'tab')).rejects.toBeInstanceOf(
      ChannelTabRefusedError
    );
    await expect(
      adapter.reorderTabs?.('channel', ['tab'])
    ).rejects.toBeInstanceOf(ChannelTabRefusedError);
  });

  it('keeps deletes and reorders local when the server is unreachable', async () => {
    const adapter = adapterFailingWith(offline);
    await expect(
      adapter.deleteTab?.('channel', 'tab')
    ).resolves.toBeUndefined();
    await expect(
      adapter.reorderTabs?.('channel', ['tab'])
    ).resolves.toBeUndefined();
    await expect(adapter.createTab?.(payload)).rejects.not.toBeInstanceOf(
      ChannelTabRefusedError
    );
  });
});
