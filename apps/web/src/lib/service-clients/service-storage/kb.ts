import type { dssFetch } from './client';
import type { CaptureKbSourceCommand } from './generated/schemas/captureKbSourceCommand';
import type { CaptureKbSourceResult } from './generated/schemas/captureKbSourceResult';
import type { CreateKbDatabaseCommand } from './generated/schemas/createKbDatabaseCommand';
import type { CreateKbGroupCommand } from './generated/schemas/createKbGroupCommand';
import type { CreateKbRecordCommand } from './generated/schemas/createKbRecordCommand';
import type { CreateKbReplicantCommand } from './generated/schemas/createKbReplicantCommand';
import type { CreateKbSmartGroupCommand } from './generated/schemas/createKbSmartGroupCommand';
import type { CreateKbSmartRuleCommand } from './generated/schemas/createKbSmartRuleCommand';
import type { KbBootstrapResponse } from './generated/schemas/kbBootstrapResponse';
import type { KbClassifyResponse } from './generated/schemas/kbClassifyResponse';
import type { KbDatabase } from './generated/schemas/kbDatabase';
import type { KbGroup } from './generated/schemas/kbGroup';
import type { KbRecordDetail } from './generated/schemas/kbRecordDetail';
import type { KbRecordSummary } from './generated/schemas/kbRecordSummary';
import type { KbSearchQuery } from './generated/schemas/kbSearchQuery';
import type { KbSearchResult } from './generated/schemas/kbSearchResult';
import type { KbSmartGroup } from './generated/schemas/kbSmartGroup';
import type { KbSmartGroupRunResult } from './generated/schemas/kbSmartGroupRunResult';
import type { KbSmartRule } from './generated/schemas/kbSmartRule';
import type { KbSmartRuleRunResult } from './generated/schemas/kbSmartRuleRunResult';
import type { KbSmartRulesResponse } from './generated/schemas/kbSmartRulesResponse';
import type { KbSortDirection } from './generated/schemas/kbSortDirection';
import type { KbTagCountsResponse } from './generated/schemas/kbTagCountsResponse';
import type { KbTagsResponse } from './generated/schemas/kbTagsResponse';
import type { RunSmartGroupRequest } from './generated/schemas/runSmartGroupRequest';
import type { UpdateKbRecordCommand } from './generated/schemas/updateKbRecordCommand';
import type { UpdateKbRecordTagsCommand } from './generated/schemas/updateKbRecordTagsCommand';
import type { UpdateKbSmartGroupCommand } from './generated/schemas/updateKbSmartGroupCommand';
import type { UpdateKbSmartRuleCommand } from './generated/schemas/updateKbSmartRuleCommand';

export type { KbSortDirection };
export type KbSearchPayload = KbSearchQuery;
export type CreateKbSmartGroupPayload = CreateKbSmartGroupCommand;
export type UpdateKbSmartGroupPayload = UpdateKbSmartGroupCommand;

export function createKbClient(fetch: typeof dssFetch) {
  return {
    async bootstrap(signal?: AbortSignal) {
      return await fetch<KbBootstrapResponse>('/kb/v1/bootstrap', {
        method: 'GET',
        signal,
      });
    },
    async createDatabase(body: CreateKbDatabaseCommand) {
      return await fetch<KbDatabase>('/kb/v1/databases', {
        method: 'POST',
        body: JSON.stringify(body),
      });
    },
    async createGroup(body: CreateKbGroupCommand) {
      return await fetch<KbGroup>('/kb/v1/groups', {
        method: 'POST',
        body: JSON.stringify(body),
      });
    },
    async listTags(databaseId?: string | null, signal?: AbortSignal) {
      const path = databaseId
        ? `/kb/v1/tags?databaseId=${encodeURIComponent(databaseId)}`
        : '/kb/v1/tags';
      return await fetch<KbTagCountsResponse>(path, {
        method: 'GET',
        signal,
      });
    },
    async createRecord(body: CreateKbRecordCommand) {
      return await fetch<KbRecordSummary>('/kb/v1/records', {
        method: 'POST',
        body: JSON.stringify(body),
      });
    },
    async captureSource(body: CaptureKbSourceCommand) {
      return await fetch<CaptureKbSourceResult>('/kb/v1/capture', {
        method: 'POST',
        body: JSON.stringify(body),
      });
    },
    async getRecord(id: string, signal?: AbortSignal) {
      return await fetch<KbRecordDetail>(
        `/kb/v1/records/${encodeURIComponent(id)}`,
        {
          method: 'GET',
          signal,
        }
      );
    },
    async getRecordBlob(id: string, signal?: AbortSignal) {
      return await fetch<Uint8Array<ArrayBuffer>>(
        `/kb/v1/records/${encodeURIComponent(id)}/blob`,
        {
          method: 'GET',
          signal,
        }
      );
    },
    async updateRecord(id: string, body: UpdateKbRecordCommand) {
      return await fetch<KbRecordDetail>(
        `/kb/v1/records/${encodeURIComponent(id)}`,
        {
          method: 'PATCH',
          body: JSON.stringify(body),
        }
      );
    },
    async updateRecordTags(id: string, body: UpdateKbRecordTagsCommand) {
      return await fetch<KbTagsResponse>(
        `/kb/v1/records/${encodeURIComponent(id)}/tags`,
        {
          method: 'POST',
          body: JSON.stringify(body),
        }
      );
    },
    async addReplicant(id: string, body: CreateKbReplicantCommand) {
      return await fetch<KbRecordDetail>(
        `/kb/v1/records/${encodeURIComponent(id)}/replicants`,
        {
          method: 'POST',
          body: JSON.stringify(body),
        }
      );
    },
    async removeReplicant(id: string, groupId: string) {
      return await fetch<KbRecordDetail>(
        `/kb/v1/records/${encodeURIComponent(id)}/replicants/${encodeURIComponent(groupId)}`,
        {
          method: 'DELETE',
        }
      );
    },
    async classifyRecord(id: string, signal?: AbortSignal) {
      return await fetch<KbClassifyResponse>(
        `/kb/v1/records/${encodeURIComponent(id)}/classify`,
        {
          method: 'POST',
          signal,
        }
      );
    },
    async search(body: KbSearchPayload, signal?: AbortSignal) {
      return await fetch<KbSearchResult>('/kb/v1/search', {
        method: 'POST',
        body: JSON.stringify(body),
        signal,
      });
    },
    async createSmartGroup(body: CreateKbSmartGroupPayload) {
      return await fetch<KbSmartGroup>('/kb/v1/smart-groups', {
        method: 'POST',
        body: JSON.stringify(body),
      });
    },
    async updateSmartGroup(id: string, body: UpdateKbSmartGroupPayload) {
      return await fetch<KbSmartGroup>(
        `/kb/v1/smart-groups/${encodeURIComponent(id)}`,
        {
          method: 'PATCH',
          body: JSON.stringify(body),
        }
      );
    },
    async deleteSmartGroup(id: string) {
      return await fetch<null>(
        `/kb/v1/smart-groups/${encodeURIComponent(id)}`,
        {
          method: 'DELETE',
        }
      );
    },
    async runSmartGroup(
      id: string,
      body: RunSmartGroupRequest = {},
      signal?: AbortSignal
    ) {
      return await fetch<KbSmartGroupRunResult>(
        `/kb/v1/smart-groups/${encodeURIComponent(id)}/run`,
        {
          method: 'POST',
          body: JSON.stringify(body),
          signal,
        }
      );
    },
    async listSmartRules(databaseId: string, signal?: AbortSignal) {
      return await fetch<KbSmartRulesResponse>(
        `/kb/v1/databases/${encodeURIComponent(databaseId)}/smart-rules`,
        {
          method: 'GET',
          signal,
        }
      );
    },
    async createSmartRule(body: CreateKbSmartRuleCommand) {
      return await fetch<KbSmartRule>('/kb/v1/smart-rules', {
        method: 'POST',
        body: JSON.stringify(body),
      });
    },
    async updateSmartRule(id: string, body: UpdateKbSmartRuleCommand) {
      return await fetch<KbSmartRule>(
        `/kb/v1/smart-rules/${encodeURIComponent(id)}`,
        {
          method: 'PATCH',
          body: JSON.stringify(body),
        }
      );
    },
    async deleteSmartRule(id: string) {
      return await fetch<null>(
        `/kb/v1/smart-rules/${encodeURIComponent(id)}`,
        {
          method: 'DELETE',
        }
      );
    },
    async runSmartRule(id: string) {
      return await fetch<KbSmartRuleRunResult>(
        `/kb/v1/smart-rules/${encodeURIComponent(id)}/run`,
        {
          method: 'POST',
        }
      );
    },
  };
}
