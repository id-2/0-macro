import { throwOnErr } from '@core/util/result';
import { queryClient } from '@queries/client';
import { Telemetry } from '@rox-one/observability';
import { authServiceClient } from '@service-auth/client';
import { queryOptions, useMutation, useQuery } from '@tanstack/solid-query';
import type {
  WorkspaceLayout,
  WorkspaceLayoutState,
} from '../core/workspace-layout';
import { workspaceLayoutKeys } from './keys';

const LIST_KEY = workspaceLayoutKeys.list.queryKey;

function workspaceLayoutsQueryOptions() {
  return queryOptions({
    queryKey: LIST_KEY,
    queryFn: async (): Promise<WorkspaceLayout[]> => {
      const { layouts } = await throwOnErr(() =>
        authServiceClient.listWorkspaceLayouts()
      );
      return layouts;
    },
    // Another device may have saved one since the dialog last opened.
    refetchOnMount: 'always',
  });
}

export function useWorkspaceLayoutsQuery() {
  return useQuery(workspaceLayoutsQueryOptions);
}

const refreshList = () => queryClient.invalidateQueries({ queryKey: LIST_KEY });

export function useCreateWorkspaceLayout() {
  return useMutation(() => ({
    mutationFn: (layout: WorkspaceLayout) =>
      Telemetry.span('workspace_layout.create', (span) => {
        span.setAttr('workspace_layout.id', layout.id);
        span.setAttr('workspace_layout.tab_count', layout.state.tabs.length);
        return throwOnErr(() =>
          authServiceClient.createWorkspaceLayout(layout)
        );
      }),
    onSettled: refreshList,
  }));
}

export function useUpdateWorkspaceLayout() {
  return useMutation(() => ({
    mutationFn: ({
      id,
      ...patch
    }: {
      id: string;
      name?: string;
      state?: WorkspaceLayoutState;
    }) =>
      Telemetry.span('workspace_layout.update', (span) => {
        span.setAttr('workspace_layout.id', id);
        return throwOnErr(() =>
          authServiceClient.updateWorkspaceLayout(id, patch)
        );
      }),
    onSettled: refreshList,
  }));
}

export function useDeleteWorkspaceLayout() {
  return useMutation(() => ({
    mutationFn: (id: string) =>
      Telemetry.span('workspace_layout.delete', (span) => {
        span.setAttr('workspace_layout.id', id);
        return throwOnErr(() => authServiceClient.deleteWorkspaceLayout(id));
      }),
    onSettled: refreshList,
  }));
}
