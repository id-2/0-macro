import { fireAndForget } from '@core/util/fireAndForget';
import { throwOnErr } from '@core/util/result';
import { useQueryAccount } from '@queries/auth/use-query-account';
import { queryClient } from '@queries/client';
import { storageServiceClient } from '@service-storage/client';
import type {
  ArchiveRegisteredSkillResponse,
  CreateRegisteredSkillPayload,
  CreateSkillBindingPayload,
  DeleteSkillBindingResponse,
  ListRegisteredSkillsResponse,
  RegisteredSkillDetail,
  RegisteredSkillSummary,
  SkillBindingRecord,
  ToggleRegisteredSkillPayload,
  ToggleRegisteredSkillResponse,
  UpdateRegisteredSkillPayload,
} from '@service-storage/skills';
import { queryOptions, useMutation, useQuery } from '@tanstack/solid-query';
import { type Accessor, onCleanup, onMount } from 'solid-js';
import {
  createSkillsBroadcastBus,
  type SkillsBroadcastBus,
  type SkillsMutationReason,
} from '../core/skills-broadcast';
import { skillsKeys } from './keys';

export { skillsKeys };

let sharedSkillsBus: SkillsBroadcastBus | null = null;

function getSharedSkillsBus(): SkillsBroadcastBus {
  if (!sharedSkillsBus) {
    sharedSkillsBus = createSkillsBroadcastBus();
  }
  return sharedSkillsBus;
}

export function broadcastSkillToggle(
  skillId: string,
  enabled: boolean,
  updatedAt: string
) {
  getSharedSkillsBus().publish({
    type: 'skill-toggled',
    skillId,
    enabled,
    updatedAt,
  });
}

export function broadcastSkillsMutation(
  reason: SkillsMutationReason,
  skillId?: string
) {
  getSharedSkillsBus().publish({
    type: 'skills-mutated',
    skillId,
    reason,
  });
}

export function invalidateSkillsQueries() {
  return queryClient.invalidateQueries({ queryKey: skillsKeys._def });
}

/**
 * Subscribe the mounted `/app/skills` view to cross-tab `BroadcastChannel('rox:skills-effective')`
 * notifications so toggling or updating a skill in one tab immediately updates every open tab.
 */
export function useSkillsCrossTabSync(accountId: Accessor<string | undefined>) {
  onMount(() => {
    const unsubscribe = getSharedSkillsBus().subscribe((event) => {
      const uid = accountId();
      if (event.type === 'skill-toggled' && uid) {
        queryClient.setQueryData<ListRegisteredSkillsResponse>(
          skillsKeys.list(uid).queryKey,
          (prev) =>
            prev
              ? {
                  items: prev.items.map((item: RegisteredSkillSummary) =>
                    item.id === event.skillId
                      ? {
                          ...item,
                          enabled: event.enabled,
                          updatedAt: event.updatedAt,
                        }
                      : item
                  ),
                }
              : prev
        );
        queryClient.setQueryData<RegisteredSkillDetail>(
          skillsKeys.detail(uid, event.skillId).queryKey,
          (prev) =>
            prev
              ? { ...prev, enabled: event.enabled, updatedAt: event.updatedAt }
              : prev
        );
      }
      fireAndForget(invalidateSkillsQueries(), 'skills');
    });
    onCleanup(unsubscribe);
  });
}

export function useSkillsListQuery() {
  const account = useQueryAccount();
  return useQuery<ListRegisteredSkillsResponse>(() =>
    queryOptions<ListRegisteredSkillsResponse>({
      queryKey: skillsKeys.list(account()?.userId).queryKey,
      enabled: Boolean(account()?.userId),
      queryFn: ({ signal }) =>
        throwOnErr(() => storageServiceClient.skills.list({}, signal)),
      staleTime: 15_000,
    })
  );
}

export function useSkillDetailQuery(skillId: Accessor<string | undefined>) {
  const account = useQueryAccount();
  return useQuery<RegisteredSkillDetail>(() =>
    queryOptions<RegisteredSkillDetail>({
      queryKey: skillsKeys.detail(account()?.userId, skillId()).queryKey,
      enabled: Boolean(account()?.userId && skillId()),
      queryFn: ({ signal }) => {
        const id = skillId();
        if (!id) throw new Error('missing skill id');
        return throwOnErr(() => storageServiceClient.skills.get(id, signal));
      },
      staleTime: 15_000,
    })
  );
}

export function useToggleSkillMutation() {
  const account = useQueryAccount();
  return useMutation<
    ToggleRegisteredSkillResponse,
    Error,
    { skillId: string; body: ToggleRegisteredSkillPayload }
  >(() => ({
    mutationFn: ({ skillId, body }) =>
      throwOnErr(() => storageServiceClient.skills.toggle(skillId, body)),
    onSuccess: (res) => {
      const uid = account()?.userId;
      if (uid) {
        queryClient.setQueryData<ListRegisteredSkillsResponse>(
          skillsKeys.list(uid).queryKey,
          (prev) =>
            prev
              ? {
                  items: prev.items.map((item) =>
                    item.id === res.skillId
                      ? {
                          ...item,
                          enabled: res.enabled,
                          updatedAt: res.updatedAt,
                        }
                      : item
                  ),
                }
              : prev
        );
        queryClient.setQueryData<RegisteredSkillDetail>(
          skillsKeys.detail(uid, res.skillId).queryKey,
          (prev) =>
            prev
              ? { ...prev, enabled: res.enabled, updatedAt: res.updatedAt }
              : prev
        );
      }
      broadcastSkillToggle(res.skillId, res.enabled, res.updatedAt);
      fireAndForget(invalidateSkillsQueries(), 'skills');
    },
  }));
}

export function useCreateSkillMutation() {
  return useMutation<
    RegisteredSkillDetail,
    Error,
    CreateRegisteredSkillPayload
  >(() => ({
    mutationFn: (body) =>
      throwOnErr(() => storageServiceClient.skills.create(body)),
    onSuccess: (created, variables) => {
      broadcastSkillsMutation(
        variables.forkFromSkillId ? 'forked' : 'created',
        created.id
      );
      fireAndForget(invalidateSkillsQueries(), 'skills');
    },
  }));
}

export function useUpdateSkillMutation() {
  return useMutation<
    RegisteredSkillDetail,
    Error,
    { skillId: string; body: UpdateRegisteredSkillPayload }
  >(() => ({
    mutationFn: ({ skillId, body }) =>
      throwOnErr(() => storageServiceClient.skills.update(skillId, body)),
    onSuccess: (updated) => {
      broadcastSkillsMutation('updated', updated.id);
      fireAndForget(invalidateSkillsQueries(), 'skills');
    },
  }));
}

export function useArchiveSkillMutation() {
  return useMutation<ArchiveRegisteredSkillResponse, Error, string>(() => ({
    mutationFn: (skillId) =>
      throwOnErr(() => storageServiceClient.skills.archive(skillId)),
    onSuccess: (archived) => {
      broadcastSkillsMutation('archived', archived.skillId);
      fireAndForget(invalidateSkillsQueries(), 'skills');
    },
  }));
}

export function useCreateSkillBindingMutation() {
  return useMutation<SkillBindingRecord, Error, CreateSkillBindingPayload>(
    () => ({
      mutationFn: (body) =>
        throwOnErr(() => storageServiceClient.skills.createBinding(body)),
      onSuccess: (binding) => {
        broadcastSkillsMutation('binding-changed', binding.skillId);
        fireAndForget(invalidateSkillsQueries(), 'skills');
      },
    })
  );
}

export function useDeleteSkillBindingMutation() {
  return useMutation<
    DeleteSkillBindingResponse,
    Error,
    { skillId: string; bindingId: string }
  >(() => ({
    mutationFn: ({ bindingId }) =>
      throwOnErr(() => storageServiceClient.skills.deleteBinding(bindingId)),
    onSuccess: (_res, variables) => {
      broadcastSkillsMutation('binding-changed', variables.skillId);
      fireAndForget(invalidateSkillsQueries(), 'skills');
    },
  }));
}
