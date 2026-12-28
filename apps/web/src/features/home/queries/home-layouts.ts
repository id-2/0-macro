import { throwOnErr } from '@core/util/result';
import { createQueryKeys } from '@lukemorales/query-key-factory';
import { queryClient } from '@queries/client';
import { Telemetry } from '@rox-one/observability';
import { authServiceClient } from '@service-auth/client';
import type {
  ApplicableHomeLayouts,
  HomeWidgetPlacement,
} from '@service-auth/generated/schemas';
import { queryOptions, useMutation, useQuery } from '@tanstack/solid-query';
import { layoutOnlyInThisBrowser } from '../bento/home-layout';

export const homeLayoutKeys = createQueryKeys('homeLayouts', {
  applicable: null,
});

const KEY = homeLayoutKeys.applicable.queryKey;

export type HomeLayouts = ApplicableHomeLayouts & {
  /** `personal` comes from this browser: the server has not taken it yet. */
  onlyInThisBrowser?: boolean;
};

function homeLayoutsQueryOptions() {
  return queryOptions({
    queryKey: KEY,
    queryFn: async (): Promise<HomeLayouts> => {
      const layouts = await throwOnErr(() =>
        authServiceClient.getHomeLayouts()
      );
      const widgets = layouts.personal ? undefined : layoutOnlyInThisBrowser();
      if (!widgets) return layouts;
      // An arrangement from before the server kept them becomes the person's
      // own, so it follows them to their other devices.
      const saved = await authServiceClient.savePersonalHomeLayout({ widgets });
      return saved.isOk()
        ? { ...layouts, personal: saved.value }
        : { ...layouts, personal: { widgets }, onlyInThisBrowser: true };
    },
    staleTime: 60_000,
    // Home opens from the browser's copy, so a failure needs no error screen.
    throwOnError: false,
  });
}

/** Every arrangement of Home that can apply to the person. */
export function useHomeLayoutsQuery() {
  return useQuery(homeLayoutsQueryOptions);
}

async function keep(change: Partial<HomeLayouts>) {
  // A read that started before the write must not bring the old one back.
  await queryClient.cancelQueries({ queryKey: KEY });
  const known = queryClient.getQueryData<HomeLayouts>(KEY);
  if (known)
    queryClient.setQueryData<HomeLayouts>(KEY, { ...known, ...change });
  else await queryClient.invalidateQueries({ queryKey: KEY });
}

/** Saves the person's own arrangement, or with `null` drops it. */
export function useSavePersonalHomeLayout() {
  return useMutation(() => ({
    mutationFn: (widgets: HomeWidgetPlacement[] | null) =>
      Telemetry.span('home_layout.save_personal', async (span) => {
        span.setAttr('home_layout.widget_count', widgets?.length ?? 0);
        if (widgets)
          return throwOnErr(() =>
            authServiceClient.savePersonalHomeLayout({ widgets })
          );
        await throwOnErr(() => authServiceClient.deletePersonalHomeLayout());
        return null;
      }),
    onSuccess: (personal) => keep({ personal, onlyInThisBrowser: false }),
  }));
}

/** Sets the default for the person's team, or with `null` drops it. */
export function useSaveTeamHomeLayout() {
  return useMutation(() => ({
    mutationFn: (widgets: HomeWidgetPlacement[] | null) =>
      Telemetry.span('home_layout.save_team', async (span) => {
        span.setAttr('home_layout.widget_count', widgets?.length ?? 0);
        if (widgets)
          return throwOnErr(() =>
            authServiceClient.saveTeamHomeLayout({ widgets })
          );
        await throwOnErr(() => authServiceClient.deleteTeamHomeLayout());
        return null;
      }),
    onSuccess: (team) => keep({ team }),
  }));
}
