import { apiKeyProviderName } from '@app/features/settings/core/agent-api-key';
import {
  removeAgentApiKey,
  useAgentApiKeyQuery,
} from '@queries/agents/agent-api-key';
import type { Accessor } from 'solid-js';
import type { ApiKeySource } from '../context/bot-profile-context';
import { readOf } from './http';

export function useApiKeySource(botId: Accessor<string>): ApiKeySource {
  const saved = useAgentApiKeyQuery(botId);

  return {
    key: readOf(saved, ({ key }) => ({
      provider: key ? apiKeyProviderName(key.provider) : undefined,
    })),
    remove: async () => {
      try {
        await removeAgentApiKey(botId());
        return { ok: true };
      } catch {
        return { ok: false, status: 0 };
      }
    },
  };
}
