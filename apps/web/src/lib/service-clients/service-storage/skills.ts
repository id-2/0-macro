import type { dssFetch } from './client';

export type SkillScopeKind = 'system' | 'personal' | 'team' | 'extension';
export type SkillBindingTargetKind = 'agent' | 'routine' | 'teammate';
export type SkillSessionAction = 'loaded' | 'unloaded';

export interface SkillRevisionRecord {
  id: string;
  skillId: string;
  revisionNumber: number;
  contentSha256: string;
  markdownBody: string;
  frontmatterJson: Record<string, unknown>;
  createdBy: string;
  createdAt: string;
}

export interface SkillBindingRecord {
  id: string;
  targetKind: SkillBindingTargetKind;
  targetId: string;
  skillId: string;
  skillSlug: string;
  skillTitle: string;
  pinnedRevisionId: string;
  pinnedRevisionNumber: number;
  pinnedSha256: string;
  createdBy: string;
  createdAt: string;
}

export interface RegisteredSkillSummary {
  id: string;
  slug: string;
  scopeKind: SkillScopeKind;
  ownerUserId?: string | null;
  ownerTeamId?: string | null;
  extensionPackageId?: string | null;
  forkedFromSkillId?: string | null;
  title: string;
  description: string;
  tags: string[];
  latestRevisionId: string;
  latestRevisionNumber: number;
  latestContentSha256: string;
  enabled: boolean;
  pinnedRevisionId?: string | null;
  activeBindingsCount: number;
  createdAt: string;
  updatedAt: string;
  archivedAt?: string | null;
}

export interface RegisteredSkillDetail extends RegisteredSkillSummary {
  latestMarkdownBody: string;
  latestFrontmatterJson: Record<string, unknown>;
  revisions: SkillRevisionRecord[];
  bindings: SkillBindingRecord[];
}

export interface ListRegisteredSkillsParams {
  scopeKind?: SkillScopeKind;
  enabledOnly?: boolean;
  query?: string;
  tag?: string;
  teamId?: string;
  includeArchived?: boolean;
}

export interface ListRegisteredSkillsResponse {
  items: RegisteredSkillSummary[];
}

export interface CreateRegisteredSkillPayload {
  slug?: string | null;
  scopeKind?: SkillScopeKind | null;
  ownerTeamId?: string | null;
  forkFromSkillId?: string | null;
  title?: string | null;
  description?: string | null;
  tags?: string[] | null;
  markdownBody?: string | null;
  frontmatterJson?: Record<string, unknown> | null;
}

export interface UpdateRegisteredSkillPayload {
  slug?: string | null;
  title?: string | null;
  description?: string | null;
  tags?: string[] | null;
  markdownBody?: string | null;
  frontmatterJson?: Record<string, unknown> | null;
}

export interface ToggleRegisteredSkillPayload {
  enabled: boolean;
  teamId?: string | null;
  pinnedRevisionId?: string | null;
}

export interface ToggleRegisteredSkillResponse {
  skillId: string;
  enabled: boolean;
  pinnedRevisionId?: string | null;
  updatedAt: string;
}

export interface ArchiveRegisteredSkillResponse {
  skillId: string;
  archivedAt: string;
}

export interface ListSkillBindingsParams {
  targetKind?: SkillBindingTargetKind;
  targetId?: string;
  skillId?: string;
}

export interface ListSkillBindingsResponse {
  items: SkillBindingRecord[];
}

export interface CreateSkillBindingPayload {
  targetKind: SkillBindingTargetKind;
  targetId: string;
  skillId: string;
  pinnedRevisionId?: string | null;
  expectedSha256?: string | null;
}

export interface DeleteSkillBindingResponse {
  bindingId: string;
  deleted: boolean;
}

export interface SkillSessionJournalEntry {
  id: string;
  sessionId: string;
  skillId: string;
  revisionId: string;
  action: SkillSessionAction;
  createdAt: string;
}

export interface ActiveSessionSkill {
  skillId: string;
  slug: string;
  title: string;
  description: string;
  scopeKind: SkillScopeKind;
  revisionId: string;
  revisionNumber: number;
  contentSha256: string;
  markdownBody: string;
  runtimeEnabled: boolean;
  loadedAt: string;
}

export interface SkillSessionState {
  sessionId: string;
  loadedSkills: ActiveSessionSkill[];
  effectiveSkills: ActiveSessionSkill[];
  journal: SkillSessionJournalEntry[];
}

export interface SessionLoadSkillPayload {
  skillId?: string | null;
  slug?: string | null;
  revisionId?: string | null;
}

export interface SessionUnloadSkillPayload {
  skillId?: string | null;
  slug?: string | null;
}

function buildQueryString(
  entries: Record<string, string | boolean | undefined>
): string {
  const search = new URLSearchParams();
  for (const [key, value] of Object.entries(entries)) {
    if (value !== undefined && value !== '') {
      search.set(key, String(value));
    }
  }
  const encoded = search.toString();
  return encoded ? `?${encoded}` : '';
}

export function createSkillsClient(fetch: typeof dssFetch) {
  return {
    async list(params: ListRegisteredSkillsParams = {}, signal?: AbortSignal) {
      const qs = buildQueryString({
        scopeKind: params.scopeKind,
        enabledOnly: params.enabledOnly,
        query: params.query,
        tag: params.tag,
        teamId: params.teamId,
        includeArchived: params.includeArchived,
      });
      return await fetch<ListRegisteredSkillsResponse>(
        `/skills/v1/skills${qs}`,
        {
          method: 'GET',
          signal,
        }
      );
    },
    async create(body: CreateRegisteredSkillPayload) {
      return await fetch<RegisteredSkillDetail>('/skills/v1/skills', {
        method: 'POST',
        body: JSON.stringify(body),
      });
    },
    async get(skillId: string, signal?: AbortSignal) {
      return await fetch<RegisteredSkillDetail>(
        `/skills/v1/skills/${encodeURIComponent(skillId)}`,
        {
          method: 'GET',
          signal,
        }
      );
    },
    async update(skillId: string, body: UpdateRegisteredSkillPayload) {
      return await fetch<RegisteredSkillDetail>(
        `/skills/v1/skills/${encodeURIComponent(skillId)}`,
        {
          method: 'PATCH',
          body: JSON.stringify(body),
        }
      );
    },
    async archive(skillId: string) {
      return await fetch<ArchiveRegisteredSkillResponse>(
        `/skills/v1/skills/${encodeURIComponent(skillId)}`,
        {
          method: 'DELETE',
        }
      );
    },
    async toggle(skillId: string, body: ToggleRegisteredSkillPayload) {
      return await fetch<ToggleRegisteredSkillResponse>(
        `/skills/v1/skills/${encodeURIComponent(skillId)}/toggle`,
        {
          method: 'POST',
          body: JSON.stringify(body),
        }
      );
    },
    async listBindings(
      params: ListSkillBindingsParams = {},
      signal?: AbortSignal
    ) {
      const qs = buildQueryString({
        targetKind: params.targetKind,
        targetId: params.targetId,
        skillId: params.skillId,
      });
      return await fetch<ListSkillBindingsResponse>(
        `/skills/v1/bindings${qs}`,
        {
          method: 'GET',
          signal,
        }
      );
    },
    async createBinding(body: CreateSkillBindingPayload) {
      return await fetch<SkillBindingRecord>('/skills/v1/bindings', {
        method: 'POST',
        body: JSON.stringify(body),
      });
    },
    async deleteBinding(bindingId: string) {
      return await fetch<DeleteSkillBindingResponse>(
        `/skills/v1/bindings/${encodeURIComponent(bindingId)}`,
        {
          method: 'DELETE',
        }
      );
    },
    async getSession(sessionId: string, signal?: AbortSignal) {
      return await fetch<SkillSessionState>(
        `/skills/v1/sessions/${encodeURIComponent(sessionId)}`,
        {
          method: 'GET',
          signal,
        }
      );
    },
    async loadSessionSkill(sessionId: string, body: SessionLoadSkillPayload) {
      return await fetch<SkillSessionState>(
        `/skills/v1/sessions/${encodeURIComponent(sessionId)}/load`,
        {
          method: 'POST',
          body: JSON.stringify(body),
        }
      );
    },
    async unloadSessionSkill(
      sessionId: string,
      body: SessionUnloadSkillPayload
    ) {
      return await fetch<SkillSessionState>(
        `/skills/v1/sessions/${encodeURIComponent(sessionId)}/unload`,
        {
          method: 'POST',
          body: JSON.stringify(body),
        }
      );
    },
  };
}
