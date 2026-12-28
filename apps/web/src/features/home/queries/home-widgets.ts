import { throwOnErr } from '@core/util/result';
import { createQueryKeys } from '@lukemorales/query-key-factory';
import { queryClient } from '@queries/client';
import { Telemetry } from '@rox-one/observability';
import { authServiceClient } from '@service-auth/client';
import type {
  HomeSurfaceReport,
  HomeWidgetSettings,
  HomeWidgetSettingsPatch,
  HomeWidgets,
} from '@service-auth/generated/schemas';
import { queryOptions, useMutation, useQuery } from '@tanstack/solid-query';
import { homeLayoutKeys } from './home-layouts';

export const homeWidgetKeys = createQueryKeys('homeWidgets', { mine: null });

const KEY = homeWidgetKeys.mine.queryKey;

function homeWidgetsQueryOptions() {
  return queryOptions({
    queryKey: KEY,
    queryFn: () => throwOnErr(() => authServiceClient.getHomeWidgets()),
    staleTime: 60_000,
    throwOnError: false,
  });
}

/** The person's widget settings and what is remembered about their use. */
export function useHomeWidgetsQuery() {
  return useQuery(homeWidgetsQueryOptions);
}

type Named<T> = { [K in keyof T]?: Exclude<T[K], null> };

/** What a patch names; the server leaves a `null` as it was. */
const named = <T extends object>(patch: T | null | undefined): Named<T> =>
  Object.fromEntries(
    Object.entries(patch ?? {}).filter(([, value]) => value !== null)
  ) as Named<T>;

export const applySettingsPatch = (
  settings: HomeWidgetSettings,
  patch: HomeWidgetSettingsPatch
): HomeWidgetSettings => ({
  mail: { ...settings.mail, ...named(patch.mail) },
  sessions: { ...settings.sessions, ...named(patch.sessions) },
  tracking: { ...settings.tracking, ...named(patch.tracking) },
});

/**
 * Changes the settings, showing the change at once. Changes are saved one at a
 * time, and only the last one settles what is shown.
 */
export function useSaveHomeWidgetSettings() {
  return useMutation(() => ({
    mutationKey: [...KEY, 'save'],
    scope: { id: 'home-widget-settings' },
    mutationFn: (patch: HomeWidgetSettingsPatch) =>
      Telemetry.span('home_widgets.save', async (span) => {
        span.setAttr('home_widgets.changed', Object.keys(patch).join(','));
        return throwOnErr(() => authServiceClient.updateHomeWidgets(patch));
      }),
    onMutate: async (patch) => {
      // A read that started before the write must not bring the old one back.
      await queryClient.cancelQueries({ queryKey: KEY });
      queryClient.setQueryData<HomeWidgets>(
        KEY,
        (known) =>
          known && {
            ...known,
            settings: applySettingsPatch(known.settings, patch),
          }
      );
    },
    onSettled: async () => {
      if (queryClient.isMutating({ mutationKey: [...KEY, 'save'] }) > 1) return;
      await queryClient.invalidateQueries({ queryKey: KEY });
    },
  }));
}

/** Tells the server what this surface shows. Answers whether it was taken. */
export function reportHomeSurface(report: HomeSurfaceReport): Promise<boolean> {
  return Telemetry.span('home_widgets.report', async (span) => {
    span.setAttr('home_widgets.surface', report.surface);
    span.setAttr('home_widgets.widget_count', report.widgets.length);
    span.setAttr('home_widgets.action_kinds', report.actions?.length ?? 0);
    const taken = (await authServiceClient.reportHomeSurface(report)).isOk();
    span.setAttr('home_widgets.taken', taken);
    return taken;
  });
}

/** Reads Home again after an agent has changed it. */
export async function refreshConfiguredHome() {
  await Promise.all([
    queryClient.invalidateQueries({ queryKey: KEY }),
    queryClient.invalidateQueries({
      queryKey: homeLayoutKeys.applicable.queryKey,
    }),
  ]);
}
